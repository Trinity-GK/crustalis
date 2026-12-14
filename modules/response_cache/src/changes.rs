//! When the data pages show changes. Every successful query passes a listener (`listen`), which
//! picks out the tables a write touched; a write to any table that a page may show marks the data
//! changed once its transaction commits (a rolled-back one never does). `flush` then moves the
//! cache to a new version, so every stored page is out of date at once: in a background task right
//! after the commit, and before and after each web request, so a visitor sent on after a save sees
//! the new page.
//!
//! Tables no page shows (sessions, the cache itself, counts and logs written while serving
//! visitors) are left out: each module lists its own (`Module::traffic_tables`).

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use futures_util::FutureExt;
use laravel::cache;
use laravel::db::{self, QueryInfo};
use laravel::prelude::*;
use laravel::time::Timestamp;

/// The cache key of the data version, shared by every site and process.
pub const DATA_VERSION: &str = "response_cache:data";

/// What a statement writes.
#[derive(Debug, PartialEq, Eq)]
pub enum Written {
    Nothing,
    Tables(Vec<String>),
    /// A change to the database's structure (`CREATE`, `ALTER`, `DROP`, `RENAME`): a migration.
    Structure,
    /// A statement it can't read: anything may have changed.
    Everything,
}

/// This application's change tracking, kept in its config (each test's application has its own).
#[derive(Clone, Default)]
pub struct Changes {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    changed: AtomicBool,
    flush_planned: AtomicBool,
    /// Whether this process changed the database's structure: it's running migrations.
    migrating: AtomicBool,
    flushing: tokio::sync::Mutex<()>,
    last: Mutex<Option<LastChange>>,
}

/// Where the latest change any process counted is kept, for the admin screen.
const LAST_CHANGE: &str = "response_cache:last_change";

/// The latest change, for the admin screen.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ResponseCacheChange")]
pub struct LastChange {
    /// The table written, or `null` for a schema change.
    pub table: Option<String>,
    #[ts(type = "string")]
    pub at: Timestamp,
}

impl Changes {
    /// The current application's change tracking, when the module set it up.
    pub fn current() -> Option<Self> {
        laravel::config().get::<Self>().cloned()
    }

    /// Watches every query of this application. Called once, when it boots.
    pub fn listen(&self) {
        let ignored: HashSet<&'static str> = cms_kernel::modules::traffic_tables().into_iter().collect();
        let changes = self.clone();

        db::listen(move |query: &QueryInfo| {
            let table = match written_tables(&query.sql) {
                Written::Nothing => return,
                Written::Structure => {
                    // Set at once, before the migration's own writes are counted at its commit.
                    changes.inner.migrating.store(true, Ordering::SeqCst);
                    None
                }
                Written::Everything => None,
                Written::Tables(tables) => match tables.into_iter().find(|table| !ignored.contains(table.as_str())) {
                    Some(table) => Some(table),
                    None => return,
                },
            };
            changes.written(table);
        });
    }

    /// Notes a write, for when its transaction commits (now, outside one).
    fn written(&self, table: Option<String>) {
        let changes = self.clone();
        let mark = {
            let table = table.clone();
            move || async move {
                changes.mark(table);
                Ok(())
            }
        };
        // Listeners run in the query's task, so `after_commit` finds its transaction. Marking is
        // synchronous, so the callback finishes on its first poll.
        match db::after_commit(mark).now_or_never() {
            Some(Ok(())) => {}
            // The transaction already failed, or the callback couldn't be deferred: count it now,
            // as a cache emptied once too often is only slower.
            _ => self.mark(table),
        }
    }

    fn mark(&self, table: Option<String>) {
        *self.inner.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(LastChange {
            table,
            at: laravel::now().timestamp(),
        });
        self.inner.changed.store(true, Ordering::SeqCst);

        // A process that changes the database's structure is running migrations, each in a
        // transaction that a flush from another connection could hold up on SQLite, so its changes
        // wait for its next request. New migrations come with a new build, whose pages are kept
        // apart anyway; queue workers and other commands, which don't migrate, flush in the
        // background.
        if self.inner.migrating.load(Ordering::SeqCst) {
            return;
        }
        if !self.inner.flush_planned.swap(true, Ordering::SeqCst) {
            let changes = self.clone();
            let planned = laravel::task::background(async move {
                changes.inner.flush_planned.store(false, Ordering::SeqCst);
                if let Err(error) = changes.flush().await {
                    tracing::warn!(%error, "the response cache couldn't count a change; it will try again");
                }
                Ok(())
            });
            if planned.is_err() {
                // Shutting down: the next request flushes.
                self.inner.flush_planned.store(false, Ordering::SeqCst);
            }
        }
    }

    /// Moves the cache to a new version when the data changed since the last flush. One flush runs
    /// at a time, so a caller returns only once every change before it is counted.
    pub async fn flush(&self) -> laravel::Result<()> {
        if !self.inner.changed.load(Ordering::SeqCst) {
            return Ok(());
        }
        let _flushing = self.inner.flushing.lock().await;
        if !self.inner.changed.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        // A new version, not an increment: a single write that waits for another connection's
        // transaction, where an increment's locking read could hold that transaction up on SQLite.
        let moved = match new_version() {
            Ok(version) => cache::put(DATA_VERSION, &version, 3650.days()).await,
            Err(error) => Err(error),
        };
        if let Err(error) = moved {
            self.inner.changed.store(true, Ordering::SeqCst);
            return Err(error);
        }

        let last = self.inner.last.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(last) = last
            && let Err(error) = cache::put(LAST_CHANGE, &last, 3650.days()).await
        {
            tracing::warn!(%error, "the response cache's last change couldn't be kept");
        }

        Ok(())
    }

    /// The latest change any process counted (the site's servers, a queue worker, the admin's).
    pub async fn last(&self) -> Option<LastChange> {
        match cache::get::<LastChange>(LAST_CHANGE).await {
            Ok(Some(last)) => Some(last),
            _ => self.inner.last.lock().unwrap_or_else(PoisonError::into_inner).clone(),
        }
    }
}

/// A data version no process has used: readers only compare it with the one their pages were
/// kept under.
fn new_version() -> laravel::Result<i64> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(i64::from_le_bytes(bytes) & i64::MAX)
}

/// The tables `sql` writes. Reads, transaction control and settings write nothing; schema changes
/// and anything unfamiliar may change everything.
pub fn written_tables(sql: &str) -> Written {
    // Most statements are reads: tell from the first word, before reading the rest.
    if Tokens::of(sql)
        .next()
        .and_then(|token| token.keyword())
        .is_none_or(|first| first == "SELECT")
    {
        return Written::Nothing;
    }
    let tokens: Vec<Token> = Tokens::of(sql).collect();
    let keyword = |index: usize| tokens.get(index).and_then(Token::keyword);

    let at = match keyword(0).as_deref() {
        None => return Written::Nothing,
        Some(
            "SELECT" | "VALUES" | "TABLE" | "SHOW" | "EXPLAIN" | "DESCRIBE" | "DESC" | "BEGIN" | "START" | "COMMIT"
            | "END" | "ROLLBACK" | "SAVEPOINT" | "RELEASE" | "SET" | "RESET" | "PRAGMA" | "ANALYZE" | "VACUUM"
            | "CHECKPOINT" | "DISCARD" | "DEALLOCATE" | "LISTEN" | "UNLISTEN" | "NOTIFY" | "USE" | "LOCK",
        ) => return Written::Nothing,
        Some("CREATE" | "ALTER" | "DROP" | "RENAME") => return Written::Structure,
        // A common table expression before the statement: the write after it, if any.
        Some("WITH") => match (0..tokens.len()).find(|&index| {
            matches!(
                keyword(index).as_deref(),
                Some("INSERT" | "UPDATE" | "DELETE" | "REPLACE" | "MERGE")
            )
        }) {
            Some(index) => index,
            None => return Written::Nothing,
        },
        Some(_) => 0,
    };

    let mut index = at + 1;
    let skip = |index: &mut usize, words: &[&str]| {
        while keyword(*index).is_some_and(|word| words.contains(&word.as_str())) {
            *index += 1;
        }
    };
    let expect = |index: &mut usize, word: &str| {
        let found = keyword(*index).as_deref() == Some(word);
        *index += 1;
        found
    };

    let into = match keyword(at).as_deref() {
        Some("INSERT") => {
            if keyword(index).as_deref() == Some("OR") {
                index += 2;
            }
            skip(&mut index, &["LOW_PRIORITY", "DELAYED", "HIGH_PRIORITY", "IGNORE"]);
            expect(&mut index, "INTO")
        }
        Some("REPLACE") => {
            skip(&mut index, &["LOW_PRIORITY", "DELAYED"]);
            expect(&mut index, "INTO")
        }
        Some("UPDATE") => {
            if keyword(index).as_deref() == Some("OR") {
                index += 2;
            }
            skip(&mut index, &["LOW_PRIORITY", "IGNORE", "ONLY"]);
            true
        }
        Some("DELETE") => {
            skip(&mut index, &["LOW_PRIORITY", "QUICK", "IGNORE"]);
            let from = expect(&mut index, "FROM");
            skip(&mut index, &["ONLY"]);
            from
        }
        Some("TRUNCATE") => {
            skip(&mut index, &["TABLE", "ONLY"]);
            true
        }
        _ => false,
    };
    if !into {
        return Written::Everything;
    }

    let mut tables = Vec::new();
    loop {
        let Some(table) = name(&tokens, &mut index) else {
            return Written::Everything;
        };
        tables.push(table);
        // Only TRUNCATE lists several tables.
        if keyword(at).as_deref() != Some("TRUNCATE") || tokens.get(index) != Some(&Token::Comma) {
            break;
        }
        index += 1;
    }

    Written::Tables(tables)
}

/// The table name at `index` (its last part, when qualified: `"public"."pages"`), in lower case.
fn name(tokens: &[Token], index: &mut usize) -> Option<String> {
    let mut name = tokens.get(*index)?.identifier()?;
    *index += 1;
    while tokens.get(*index) == Some(&Token::Dot)
        && let Some(part) = tokens.get(*index + 1).and_then(Token::identifier)
    {
        name = part;
        *index += 2;
    }

    (!name.is_empty()).then(|| name.to_ascii_lowercase())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Word(String),
    Quoted(String),
    Dot,
    Comma,
    Other,
}

impl Token {
    fn keyword(&self) -> Option<String> {
        match self {
            Self::Word(word) => Some(word.to_ascii_uppercase()),
            _ => None,
        }
    }

    fn identifier(&self) -> Option<String> {
        match self {
            Self::Word(name) | Self::Quoted(name) => Some(name.clone()),
            _ => None,
        }
    }
}

/// Splits SQL into words, quoted names and punctuation, leaving out comments and string literals.
struct Tokens<'a> {
    rest: &'a str,
}

impl<'a> Tokens<'a> {
    fn of(sql: &'a str) -> Self {
        Self { rest: sql }
    }
}

impl Iterator for Tokens<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        loop {
            let rest = self.rest.trim_start();
            let first = rest.chars().next()?;
            let (token, length) = match first {
                _ if rest.starts_with("--") => (None, rest.find('\n').unwrap_or(rest.len())),
                _ if rest.starts_with("/*") => (None, rest.find("*/").map_or(rest.len(), |end| end + 2)),
                '"' | '`' | '[' => {
                    let close = match first {
                        '[' => ']',
                        quote => quote,
                    };
                    let end = rest[1..].find(close).map_or(rest.len(), |end| end + 1);
                    (Some(Token::Quoted(rest[1..end].to_owned())), (end + 1).min(rest.len()))
                }
                '\'' => (Some(Token::Other), literal_length(rest)),
                ',' => (Some(Token::Comma), 1),
                '.' => (Some(Token::Dot), 1),
                _ if first.is_alphanumeric() || first == '_' => {
                    let end = rest
                        .find(|character: char| !(character.is_alphanumeric() || matches!(character, '_' | '$')))
                        .unwrap_or(rest.len());
                    (Some(Token::Word(rest[..end].to_owned())), end)
                }
                _ => (Some(Token::Other), first.len_utf8()),
            };
            self.rest = &rest[length..];
            if token.is_some() {
                return token;
            }
        }
    }
}

/// How long the string literal at the start of `sql` is, quotes included; `''` inside is a quote.
fn literal_length(sql: &str) -> usize {
    let bytes = sql.as_bytes();
    let mut index = 1;
    while index < bytes.len() {
        if bytes[index] == b'\'' {
            if bytes.get(index + 1) != Some(&b'\'') {
                return index + 1;
            }
            index += 1;
        }
        index += 1;
    }

    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables(names: &[&str]) -> Written {
        Written::Tables(names.iter().map(|name| (*name).to_owned()).collect())
    }

    #[test]
    fn writes_name_their_table() {
        assert_eq!(
            written_tables(r#"INSERT INTO "pages" ("title") VALUES ($1)"#),
            tables(&["pages"])
        );
        assert_eq!(
            written_tables("insert into pages (title) values (?)"),
            tables(&["pages"])
        );
        assert_eq!(
            written_tables("INSERT OR IGNORE INTO tags (name) VALUES (?)"),
            tables(&["tags"])
        );
        assert_eq!(
            written_tables("INSERT IGNORE INTO `tags` (name) VALUES (?)"),
            tables(&["tags"])
        );
        assert_eq!(
            written_tables("REPLACE INTO settings (key) VALUES (?)"),
            tables(&["settings"])
        );
        assert_eq!(
            written_tables(r#"UPDATE "pages" SET "title" = $1 WHERE "id" = $2"#),
            tables(&["pages"])
        );
        assert_eq!(
            written_tables("UPDATE OR REPLACE menu_items SET x = 1"),
            tables(&["menu_items"])
        );
        assert_eq!(
            written_tables(r#"DELETE FROM "page_tag" WHERE "page_id" = $1"#),
            tables(&["page_tag"])
        );
        assert_eq!(
            written_tables("DELETE FROM ONLY media WHERE id = 1"),
            tables(&["media"])
        );
        assert_eq!(
            written_tables(r#"UPDATE "public"."pages" SET x = 1"#),
            tables(&["pages"])
        );
        assert_eq!(written_tables(r#"UPDATE public."pages" SET x = 1"#), tables(&["pages"]));
        assert_eq!(written_tables("UPDATE public.pages SET x = 1"), tables(&["pages"]));
        assert_eq!(written_tables("TRUNCATE TABLE pages, tags"), tables(&["pages", "tags"]));
        assert_eq!(
            written_tables("  -- a note\n /* and another */ INSERT INTO page_views (path) VALUES ('x')"),
            tables(&["page_views"])
        );
    }

    #[test]
    fn a_write_after_a_common_table_expression_is_found() {
        assert_eq!(
            written_tables("WITH old AS (SELECT id FROM pages) DELETE FROM tags WHERE id IN (SELECT id FROM old)"),
            tables(&["tags"])
        );
        assert_eq!(written_tables("WITH x AS (SELECT 1) SELECT * FROM x"), Written::Nothing);
    }

    #[test]
    fn reads_and_transaction_control_write_nothing() {
        for sql in [
            r#"SELECT * FROM "pages" WHERE "title" = 'INSERT INTO x'"#,
            "select 1",
            "BEGIN",
            "COMMIT",
            "ROLLBACK TO SAVEPOINT laravel_1",
            "SAVEPOINT laravel_1",
            "RELEASE SAVEPOINT laravel_1",
            "PRAGMA foreign_keys = ON",
            "SET statement_timeout = 0",
            "",
            "   ",
        ] {
            assert_eq!(written_tables(sql), Written::Nothing, "{sql}");
        }
    }

    #[test]
    fn schema_changes_are_told_apart_and_strange_statements_change_everything() {
        for sql in [
            "CREATE TABLE pages (id integer)",
            "ALTER TABLE pages ADD COLUMN x text",
            "drop table pages",
            "RENAME TABLE a TO b",
        ] {
            assert_eq!(written_tables(sql), Written::Structure, "{sql}");
        }
        for sql in [
            "MERGE INTO pages USING x ON true",
            "COPY pages FROM stdin",
            "INSERT pages VALUES (1)",
        ] {
            assert_eq!(written_tables(sql), Written::Everything, "{sql}");
        }
    }

    #[test]
    fn a_quoted_table_name_keeps_its_case_folded() {
        assert_eq!(written_tables(r#"DELETE FROM "Pages""#), tables(&["pages"]));
        assert_eq!(written_tables("DELETE FROM [pages]"), tables(&["pages"]));
    }
}
