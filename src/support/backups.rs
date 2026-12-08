//! Database backups: `pg_dump` (custom format) on PostgreSQL, `VACUUM INTO` on SQLite. Each dump is
//! written to a temporary file, then stored on `BACKUP_DISK` under `backups/`: the private `local`
//! disk by default (`storage/app/private/backups`), or an object store such as `s3` so that every
//! instance lists the same backups and none are lost with a server. The newest `BACKUP_KEEP` are kept.
//!
//! A dump is the whole database (password hashes, 2FA secrets, tokens), so: names end in a random
//! part nobody can guess, even on a bucket that turns out to be public; the scratch folder is
//! readable by this user only; and the database password never appears on a command line, where
//! other users could see it in the process list or an error message could carry it into the logs.

use laravel::config::Section;
use laravel::config::database::{Database, Source};
use laravel::db;
use laravel::process;
use laravel::storage::{self, Disk, FileResponse};
use laravel::stream::TryStreamExt;
use laravel::time::ToSpan;
use percent_encoding::percent_decode_str;
use serde::Serialize;
use ts_rs::TS;

const DIRECTORY: &str = "backups";

#[derive(Debug, Clone, Section)]
pub struct BackupConfig {
    /// Where backups are stored: `local` (this server's private storage) or an object store like `s3`.
    #[env("BACKUP_DISK", default = "local")]
    pub disk: String,

    #[env("BACKUP_KEEP", default = 14)]
    pub keep: usize,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct BackupFile {
    pub name: String,
    pub size: u64,
}

pub async fn run() -> laravel::Result<String> {
    let stamp = stamp();
    let url = database_url()?;

    let scratch = std::env::temp_dir().join(format!("cms-backup-{}", laravel::str::random(12)));
    private_dir(&scratch).await?;

    let dumped = match dump(&url, &stamp, &scratch).await {
        // The whole dump is read into memory, which is fine for a CMS database; stream it instead
        // if dumps grow to gigabytes.
        Ok((name, path)) => tokio::fs::read(&path)
            .await
            .map(|bytes| (name, bytes))
            .map_err(Into::into),
        Err(error) => Err(error),
    };

    let _ = tokio::fs::remove_dir_all(&scratch).await;
    let (name, bytes) = dumped?;

    save(&name, bytes).await?;

    Ok(name)
}

/// Stores a dump on the backup disk, then drops all but the newest `BACKUP_KEEP`.
pub async fn save(name: &str, bytes: Vec<u8>) -> laravel::Result<()> {
    disk()?.put(&format!("{DIRECTORY}/{name}"), bytes).await?;

    prune(config().keep.max(1)).await
}

/// Every backup on the backup disk, newest first.
pub async fn list() -> laravel::Result<Vec<BackupFile>> {
    let disk = disk()?;

    let paths: Vec<String> = match disk.files(DIRECTORY).try_collect().await {
        Ok(paths) => paths,
        // No backups yet: a local disk has no directory until the first one.
        Err(_) => return Ok(Vec::new()),
    };

    let mut files = Vec::new();
    for path in paths {
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        if is_backup_name(&name) {
            files.push(BackupFile {
                size: disk.size(&path).await?,
                name,
            });
        }
    }

    files.sort_by(|a, b| b.name.cmp(&a.name));

    Ok(files)
}

/// A download of one backup, only for names that look like ours (no traversal).
pub fn download(name: &str) -> Option<laravel::Result<FileResponse>> {
    is_backup_name(name).then(|| disk().and_then(|disk| disk.download(&format!("{DIRECTORY}/{name}"))))
}

async fn dump(url: &str, stamp: &str, scratch: &std::path::Path) -> laravel::Result<(String, std::path::PathBuf)> {
    if url.starts_with("postgres") {
        let name = format!("backup-{stamp}.dump");
        let path = scratch.join(&name);
        let file = path.to_string_lossy().to_string();

        postgres(
            url,
            &["pg_dump", "--format=custom", "--no-owner", "--file", file.as_str()],
        )?
        .run()
        .await?
        .ensure_successful()?;

        Ok((name, path))
    } else {
        let name = format!("backup-{stamp}.sqlite");
        let path = scratch.join(&name);
        let file = path.to_string_lossy().to_string();

        db::query!("VACUUM INTO {file}").statement().await?;

        Ok((name, path))
    }
}

/// Replaces the database with the backup `name`, after saving the database as it is now as a new
/// backup (whose name is returned), so a restore can itself be undone.
///
/// PostgreSQL restores with `pg_restore --clean --single-transaction`: all or nothing. SQLite swaps
/// the database file, so the app and its workers must be stopped first; a database with a live
/// write-ahead log is refused.
pub async fn restore(name: &str) -> laravel::Result<String> {
    let path = format!("{DIRECTORY}/{name}");
    let disk = disk()?;
    if !is_backup_name(name) || !disk.exists(&path).await? {
        return Err(laravel::Error::msg(format!("There's no backup named {name}.")));
    }

    let url = database_url()?;
    let postgres_url = url.starts_with("postgres");
    let expected = match postgres_url {
        true => ".dump",
        false => ".sqlite",
    };
    if !name.ends_with(expected) {
        return Err(laravel::Error::msg(format!(
            "{name} is from another kind of database: this one restores {expected} backups."
        )));
    }

    let bytes = disk.get_with_limit(&path, MAX_RESTORE_BYTES).await?;

    if !postgres_url {
        let target = sqlite_path(&url)?;
        let saved = format!("backup-{}.sqlite", stamp());
        save(&saved, sqlite_snapshot(&target).await?).await?;
        replace_sqlite(&target, &bytes).await?;

        return Ok(saved);
    }

    let saved = run().await?;

    let scratch = std::env::temp_dir().join(format!("cms-restore-{}", laravel::str::random(12)));
    private_dir(&scratch).await?;
    let file = scratch.join(name);
    let restored: laravel::Result<()> = async {
        tokio::fs::write(&file, &bytes).await?;
        pg_restore(&url, &file.to_string_lossy())?
            .run()
            .await?
            .ensure_successful()?;
        Ok(())
    }
    .await;
    let _ = tokio::fs::remove_dir_all(&scratch).await;
    restored?;

    Ok(saved)
}

/// Dumps bigger than this can't be restored from the backup disk in one piece.
const MAX_RESTORE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

fn stamp() -> String {
    format!(
        "{}-{}",
        laravel::now().strftime("%Y%m%d-%H%M%S"),
        laravel::str::random(16)
    )
}

/// A PostgreSQL client command (`pg_dump`, `pg_restore`) for the database at `url`. The password
/// goes in `PGPASSWORD`, never on the command line.
fn postgres(url: &str, command: &[&str]) -> laravel::Result<process::Process> {
    let (arguments, password) = postgres_command(url, command)?;

    let mut process = process::Process::new(arguments).timeout(30.minutes());
    if let Some(password) = password {
        process = process.env("PGPASSWORD", password);
    }

    Ok(process)
}

/// The arguments and the password for [`postgres`].
fn postgres_command(url: &str, command: &[&str]) -> laravel::Result<(Vec<String>, Option<String>)> {
    let (url, password) = split_password(url)?;
    let mut arguments: Vec<String> = command.iter().map(|argument| (*argument).to_owned()).collect();
    arguments.extend(["--dbname".to_owned(), url]);

    Ok((arguments, password))
}

const PG_RESTORE: [&str; 5] = [
    "pg_restore",
    "--clean",
    "--if-exists",
    "--no-owner",
    "--single-transaction",
];

fn pg_restore(url: &str, file: &str) -> laravel::Result<process::Process> {
    postgres(url, &[&PG_RESTORE[..], &[file]].concat())
}

/// The file a `sqlite:` URL points at.
fn sqlite_path(url: &str) -> laravel::Result<std::path::PathBuf> {
    let rest = url
        .strip_prefix("sqlite://")
        .or_else(|| url.strip_prefix("sqlite:"))
        .unwrap_or(url);
    let path = rest.split('?').next().unwrap_or_default();
    // `//./G:/app/db.sqlite`, the Windows device path the tests use.
    let path = path.strip_prefix("//./").unwrap_or(path);

    match path.is_empty() || path.contains(":memory:") {
        true => Err(laravel::Error::msg("an in-memory SQLite database can't be restored")),
        false => Ok(std::path::PathBuf::from(path)),
    }
}

fn sidecar(target: &std::path::Path, suffix: &str) -> std::path::PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(suffix);
    std::path::PathBuf::from(name)
}

/// The SQLite database's file as it is, refusing while something has it open for writing (its
/// write-ahead log has content): copying or replacing the file then would lose or corrupt data.
async fn sqlite_snapshot(target: &std::path::Path) -> laravel::Result<Vec<u8>> {
    let wal = tokio::fs::metadata(sidecar(target, "-wal")).await;
    if wal.is_ok_and(|wal| wal.len() > 0) {
        return Err(laravel::Error::msg(
            "the SQLite database is in use: stop the app, its queue workers and scheduler, then restore",
        ));
    }

    Ok(tokio::fs::read(target).await?)
}

/// Swaps in the backup in one step (write beside, then rename), then drops the old database's
/// write-ahead log and shared memory so SQLite doesn't replay them onto the restored file.
async fn replace_sqlite(target: &std::path::Path, bytes: &[u8]) -> laravel::Result<()> {
    let incoming = sidecar(target, ".restoring");
    tokio::fs::write(&incoming, bytes).await?;
    tokio::fs::rename(&incoming, target).await?;

    for suffix in ["-wal", "-shm"] {
        let _ = tokio::fs::remove_file(sidecar(target, suffix)).await;
    }

    Ok(())
}

/// Creates `path` so that only this user can read what goes in it.
async fn private_dir(path: &std::path::Path) -> laravel::Result<()> {
    let mut builder = tokio::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);

    Ok(builder.create(path).await?)
}

/// The database URL without its password, and the password (for `PGPASSWORD`).
fn split_password(url: &str) -> laravel::Result<(String, Option<String>)> {
    let mut parsed = url::Url::parse(url).map_err(|_| laravel::Error::msg("DATABASE_URL isn't a valid URL"))?;
    let password = parsed
        .password()
        .map(|password| percent_decode_str(password).decode_utf8_lossy().into_owned());
    let _ = parsed.set_password(None);

    Ok((parsed.to_string(), password))
}

fn is_backup_name(name: &str) -> bool {
    name.starts_with("backup-")
        && (name.ends_with(".dump") || name.ends_with(".sqlite"))
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
}

async fn prune(keep: usize) -> laravel::Result<()> {
    let disk = disk()?;

    for file in list().await?.into_iter().skip(keep) {
        disk.delete(&format!("{DIRECTORY}/{}", file.name)).await?;
    }

    Ok(())
}

fn config() -> BackupConfig {
    laravel::config().section::<BackupConfig>().clone()
}

fn disk() -> laravel::Result<Disk> {
    storage::disk(&config().disk)
}

fn database_url() -> laravel::Result<String> {
    let config = laravel::config();
    let database = config.section::<Database>();

    let Some(connection) = database.connections.get(&database.default) else {
        return Err(laravel::Error::msg("the default database connection isn't configured"));
    };

    match &connection.source {
        Source::Url(url) => Ok(url.clone()),
        _ => Err(laravel::Error::msg(
            "backups need the database configured by URL (DATABASE_URL)",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{PG_RESTORE, postgres_command, replace_sqlite, sidecar, split_password, sqlite_path, sqlite_snapshot};

    #[test]
    fn postgres_tools_get_the_password_from_the_environment() {
        let (arguments, password) = postgres_command("postgres://cms:secret@db/cms", &PG_RESTORE).unwrap();

        assert_eq!(arguments.last().map(String::as_str), Some("postgres://cms@db/cms"));
        assert!(arguments.iter().all(|argument| !argument.contains("secret")));
        assert!(arguments.contains(&"--single-transaction".to_owned()));
        assert_eq!(password.as_deref(), Some("secret"));
    }

    #[test]
    fn sqlite_urls_point_at_their_file() {
        assert_eq!(
            sqlite_path("sqlite://storage/app/database.sqlite?mode=rwc").unwrap(),
            std::path::PathBuf::from("storage/app/database.sqlite")
        );
        assert_eq!(
            sqlite_path("sqlite:////./G:/app/test.sqlite?mode=rwc").unwrap(),
            std::path::PathBuf::from("G:/app/test.sqlite")
        );
        assert!(sqlite_path("sqlite::memory:").is_err());
    }

    #[tokio::test]
    async fn a_sqlite_restore_swaps_the_file_and_drops_the_old_log() {
        let dir = std::env::temp_dir().join(format!("cms-restore-test-{}", std::process::id()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let target = dir.join("db.sqlite");
        tokio::fs::write(&target, b"current").await.unwrap();
        tokio::fs::write(sidecar(&target, "-shm"), b"shm").await.unwrap();

        assert_eq!(sqlite_snapshot(&target).await.unwrap(), b"current");
        replace_sqlite(&target, b"from backup").await.unwrap();

        assert_eq!(tokio::fs::read(&target).await.unwrap(), b"from backup");
        assert!(!sidecar(&target, "-shm").exists());

        // A database something is writing to is left alone.
        tokio::fs::write(sidecar(&target, "-wal"), b"pending writes")
            .await
            .unwrap();
        assert!(sqlite_snapshot(&target).await.is_err());

        tokio::fs::remove_dir_all(&dir).await.unwrap();
    }

    #[test]
    fn the_password_is_taken_out_of_the_database_url() {
        let (url, password) = split_password("postgres://cms:p%40ss%3Aword@db:5432/cms?sslmode=require").unwrap();

        assert_eq!(url, "postgres://cms@db:5432/cms?sslmode=require");
        assert_eq!(password.as_deref(), Some("p@ss:word"));
        assert_eq!(split_password("postgres://db/cms").unwrap().1, None);
    }
}
