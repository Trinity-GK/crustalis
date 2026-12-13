//! Counting what the app does. Requests (web middleware) and slow queries (`db::listen`) are added
//! up in memory and written every `INSIGHTS_FLUSH_SECONDS`, on the next request or job, as one
//! row per route or query and five-minute bucket. Jobs, scheduled tasks and errors are rare enough
//! to write as they happen.
//!
//! Nothing about visitors is kept: a request is its method and route pattern (`/pages/{page}`),
//! never its path, query string, address or user; a query is its SQL with placeholders, never the
//! bound values; an error is its type, a scrubbed message and where it was created.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use laravel::db::{self, col, values};
use laravel::event::{Event, listener};
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::queue::events::{JobOutcome, JobProcessed};
use laravel::schedule::events::{ScheduledTaskFinished, ScheduledTaskSkipped};
use sha2::{Digest, Sha256};

use cms_kernel::support::error_reporting::scrub;

use crate::InsightsConfig;

/// Requests, queries and jobs are counted per bucket of this many seconds.
pub const BUCKET_SECONDS: i64 = 300;

/// The longest SQL kept for a query; the rest is cut.
const MAX_SQL: usize = 2000;

#[derive(Default)]
struct Totals {
    count: i64,
    failed: i64,
    slow: i64,
    total_ms: i64,
    max_ms: i64,
}

impl Totals {
    fn add(&mut self, ms: i64, failed: bool, slow: bool) {
        self.count += 1;
        self.failed += i64::from(failed);
        self.slow += i64::from(slow);
        self.total_ms += ms;
        self.max_ms = self.max_ms.max(ms);
    }
}

#[derive(Default)]
struct Buffer {
    /// When the oldest entry was added, in Unix seconds; `None` while empty.
    since: Option<i64>,
    requests: HashMap<(i64, String, String), Totals>,
    /// Keyed by bucket and fingerprint; the SQL and location ride along.
    queries: HashMap<(i64, String), (String, String, Totals)>,
}

static BUFFER: Mutex<Option<Buffer>> = Mutex::new(None);

fn with_buffer<T>(change: impl FnOnce(&mut Buffer) -> T) -> T {
    let mut guard = BUFFER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let buffer = guard.get_or_insert_with(Buffer::default);
    if buffer.since.is_none() {
        buffer.since = Some(now());
    }
    change(buffer)
}

fn now() -> i64 {
    laravel::now().timestamp().as_second()
}

/// The start of the bucket `at` (Unix seconds) falls in.
pub fn bucket(at: i64) -> i64 {
    at - at.rem_euclid(BUCKET_SECONDS)
}

fn config() -> InsightsConfig {
    laravel::config().section::<InsightsConfig>().clone()
}

/// Times each web request and counts it under its route pattern.
#[middleware]
pub async fn record_requests(request: Request, next: Next) -> laravel::Result<Response> {
    let config = config();
    if !config.enabled {
        return Ok(next.run(request).await);
    }

    let method = request.method().as_str().to_owned();
    let route = request.current_route().map(|route| route.uri().to_owned());
    let started = Instant::now();
    let response = next.run(request).await;
    let ms = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);

    // A request no route matched is a 404 for a made-up address: counting each path would let
    // anyone fill the table, and the redirects module's 404 log already lists them.
    if let Some(route) = route {
        let failed = response.status().is_server_error();
        let slow = ms >= config.slow_request_ms;
        with_buffer(|buffer| {
            buffer
                .requests
                .entry((bucket(now()), method, route))
                .or_default()
                .add(ms, failed, slow);
        });
    }

    if let Err(error) = flush_if_due(&config).await {
        tracing::warn!(%error, "insights couldn't be saved");
    }

    Ok(response)
}

/// Starts listening for slow queries; asked once when the app boots.
pub fn listen_for_queries() {
    db::listen(|query| {
        let config = config();
        if !config.enabled {
            return;
        }
        let ms = i64::try_from(query.elapsed.as_millis()).unwrap_or(i64::MAX);
        if ms < config.slow_query_ms || query.sql.contains("insight_") {
            return;
        }

        let sql = normalize(&query.sql);
        let location = query.location.to_string();
        let fingerprint = fingerprint(&[&sql, &location]);
        with_buffer(|buffer| {
            buffer
                .queries
                .entry((bucket(now()), fingerprint))
                .or_insert_with(|| (sql, location, Totals::default()))
                .2
                .add(ms, false, true);
        });
    });
}

/// `sql` with literals replaced by `?` and runs of whitespace by one space, so the same query
/// with other values counts as one, cut to [`MAX_SQL`] characters.
pub fn normalize(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len());
    let mut chars = sql.chars().peekable();
    let mut last_space = false;

    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                // A string literal, with '' as an escaped quote.
                while let Some(next) = chars.next() {
                    if next == '\'' {
                        if chars.peek() == Some(&'\'') {
                            chars.next();
                        } else {
                            break;
                        }
                    }
                }
                out.push('?');
                last_space = false;
            }
            c if c.is_ascii_digit() && !out.ends_with(|p: char| p.is_alphanumeric() || p == '_' || p == '$') => {
                while chars.peek().is_some_and(|next| next.is_ascii_digit() || *next == '.') {
                    chars.next();
                }
                out.push('?');
                last_space = false;
            }
            '$' if chars.peek().is_some_and(char::is_ascii_digit) => {
                // PostgreSQL placeholders ($1, $2) become the same ? as the others.
                while chars.peek().is_some_and(char::is_ascii_digit) {
                    chars.next();
                }
                out.push('?');
                last_space = false;
            }
            c if c.is_whitespace() => {
                if !last_space && !out.is_empty() {
                    out.push(' ');
                }
                last_space = true;
            }
            c => {
                out.push(c);
                last_space = false;
            }
        }
    }

    // `IN (?, ?, ?)` with any number of values is one query.
    while let Some(start) = out.find("?, ?") {
        out.replace_range(start..start + 4, "?");
    }

    out.trim_end().chars().take(MAX_SQL).collect()
}

/// A short, stable key for a combination of strings.
pub fn fingerprint(parts: &[&str]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    hex::encode(&hash.finalize()[..8])
}

async fn flush_if_due(config: &InsightsConfig) -> laravel::Result<()> {
    let due = {
        let guard = BUFFER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .as_ref()
            .and_then(|buffer| buffer.since)
            .is_some_and(|since| now() - since >= config.flush_seconds)
    };

    match due {
        true => flush().await,
        false => Ok(()),
    }
}

/// Writes what this process counted so far.
pub async fn flush() -> laravel::Result<()> {
    let Some(buffer) = BUFFER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take() else {
        return Ok(());
    };

    for ((bucket, method, route), totals) in buffer.requests {
        db::table("insight_requests")
            .upsert(
                values! {
                    bucket: bucket,
                    method: method.as_str(),
                    route: route.as_str(),
                    count: totals.count,
                    failed: totals.failed,
                    slow: totals.slow,
                    total_ms: totals.total_ms,
                    max_ms: totals.max_ms,
                },
                ["bucket", "method", "route"],
                values! {
                    count: col("insight_requests.count") + db::excluded("count"),
                    failed: col("insight_requests.failed") + db::excluded("failed"),
                    slow: col("insight_requests.slow") + db::excluded("slow"),
                    total_ms: col("insight_requests.total_ms") + db::excluded("total_ms"),
                },
            )
            .await?;
        db::table("insight_requests")
            .filter(
                col("bucket").eq(bucket)
                    & col("method").eq(method.as_str())
                    & col("route").eq(route.as_str())
                    & col("max_ms").lt(totals.max_ms),
            )
            .update(values! { max_ms: totals.max_ms })
            .await?;
    }

    for ((bucket, fingerprint), (sql, location, totals)) in buffer.queries {
        db::table("insight_queries")
            .upsert(
                values! {
                    bucket: bucket,
                    fingerprint: fingerprint.as_str(),
                    sql: sql.as_str(),
                    location: location.as_str(),
                    count: totals.count,
                    total_ms: totals.total_ms,
                    max_ms: totals.max_ms,
                },
                ["bucket", "fingerprint"],
                values! {
                    count: col("insight_queries.count") + db::excluded("count"),
                    total_ms: col("insight_queries.total_ms") + db::excluded("total_ms"),
                },
            )
            .await?;
        db::table("insight_queries")
            .filter(
                col("bucket").eq(bucket)
                    & col("fingerprint").eq(fingerprint.as_str())
                    & col("max_ms").lt(totals.max_ms),
            )
            .update(values! { max_ms: totals.max_ms })
            .await?;
    }

    Ok(())
}

/// Counts each job attempt that ended, and writes what queries the worker counted.
#[listener]
pub async fn record_job(event: Event<JobProcessed>) -> laravel::Result<()> {
    let config = config();
    if !config.enabled {
        return Ok(());
    }
    // A release or retry is counted when the attempt that settles it ends.
    let failed = match event.outcome {
        JobOutcome::Failed => 1i64,
        JobOutcome::Succeeded | JobOutcome::Deleted | JobOutcome::MissingModels | JobOutcome::Debounced => 0,
        _ => return Ok(()),
    };
    let ms = i64::try_from(event.duration.as_millis()).unwrap_or(i64::MAX);
    let bucket = bucket(now());

    db::table("insight_jobs")
        .upsert(
            values! {
                bucket: bucket,
                job: event.job.name.as_str(),
                queue: event.job.queue.as_str(),
                processed: 1i64,
                failed: failed,
                total_ms: ms,
                max_ms: ms,
            },
            ["bucket", "job", "queue"],
            values! {
                processed: col("insight_jobs.processed") + db::excluded("processed"),
                failed: col("insight_jobs.failed") + db::excluded("failed"),
                total_ms: col("insight_jobs.total_ms") + db::excluded("total_ms"),
            },
        )
        .await?;
    db::table("insight_jobs")
        .filter(
            col("bucket").eq(bucket)
                & col("job").eq(event.job.name.as_str())
                & col("queue").eq(event.job.queue.as_str())
                & col("max_ms").lt(ms),
        )
        .update(values! { max_ms: ms })
        .await?;

    flush_if_due(&config).await
}

/// Keeps each scheduled task's latest run, and tells admins when one that was passing fails.
#[listener]
pub async fn record_task(event: Event<ScheduledTaskFinished>) -> laravel::Result<()> {
    if !config().enabled {
        return Ok(());
    }
    let result = &event.result;
    let error = result
        .error
        .as_ref()
        .map(|error| scrub(&error.chain().map(ToString::to_string).collect::<Vec<_>>().join(": ")))
        .or_else(|| {
            result
                .exit_code
                .filter(|code| *code != 0)
                .map(|code| format!("exited with code {code}"))
        });
    let ms = i64::try_from(result.duration.as_millis()).unwrap_or(i64::MAX);

    finished(&result.task.name, ms, error.as_deref()).await
}

/// Records a finished run of `task`, failed when there's an `error`, and tells admins when it
/// fails after its last run didn't (a task failing every night is one notice, not one a night).
pub async fn finished(task: &str, ms: i64, error: Option<&str>) -> laravel::Result<()> {
    let status = if error.is_some() { "failed" } else { "ok" };
    let was: Option<String> = db::table("insight_tasks")
        .filter(col("task").eq(task))
        .value("last_status")
        .await?;

    record_run(task, status, ms, error).await?;

    if status == "failed" && was.as_deref() != Some("failed") {
        crate::notify_task_failed(task).await;
    }

    Ok(())
}

/// A task another runner took, or that a predicate held back, still shows when it was due.
#[listener]
pub async fn record_skipped_task(event: Event<ScheduledTaskSkipped>) -> laravel::Result<()> {
    if !config().enabled {
        return Ok(());
    }
    let known = db::table("insight_tasks")
        .filter(col("task").eq(event.task.name.as_str()))
        .count()
        .await?;
    if known == 0 {
        record_run(&event.task.name, "skipped", 0, None).await?;
    }

    Ok(())
}

pub async fn record_run(task: &str, status: &str, ms: i64, error: Option<&str>) -> laravel::Result<()> {
    let at = laravel::now().timestamp();
    let ran = i64::from(status != "skipped");
    let failed = i64::from(status == "failed");

    db::table("insight_tasks")
        .upsert(
            values! {
                task: task,
                runs: ran,
                failures: failed,
                last_status: status,
                last_duration_ms: ms,
                last_error: error,
                last_run_at: at,
                created_at: at,
                updated_at: at,
            },
            ["task"],
            values! {
                runs: col("insight_tasks.runs") + db::excluded("runs"),
                failures: col("insight_tasks.failures") + db::excluded("failures"),
                last_status: db::excluded("last_status"),
                last_duration_ms: db::excluded("last_duration_ms"),
                last_error: db::excluded("last_error"),
                last_run_at: db::excluded("last_run_at"),
                updated_at: db::excluded("updated_at"),
            },
        )
        .await?;

    Ok(())
}

/// One error the app reported (a server failure), grouped by its type and where it was created.
#[derive(Debug, Clone)]
pub struct Failure {
    pub kind: String,
    pub message: String,
    pub location: String,
}

impl Failure {
    pub fn of(error: &laravel::Error) -> Self {
        Self {
            kind: error.type_name().to_owned(),
            message: scrub(&error.chain().map(ToString::to_string).collect::<Vec<_>>().join(": "))
                .chars()
                .take(2000)
                .collect(),
            location: error.location().map(ToString::to_string).unwrap_or_default(),
        }
    }
}

/// Counts one more sighting of `failure`, keeping its newest message.
pub async fn record_error(failure: Failure) -> laravel::Result<()> {
    let at = laravel::now().timestamp();
    let fingerprint = fingerprint(&[&failure.kind, &failure.location]);
    let location: String = failure.location.chars().take(255).collect();
    let kind: String = failure.kind.chars().take(255).collect();

    db::table("insight_errors")
        .upsert(
            values! {
                fingerprint: fingerprint.as_str(),
                kind: kind.as_str(),
                message: failure.message.as_str(),
                location: location.as_str(),
                count: 1i64,
                created_at: at,
                updated_at: at,
            },
            ["fingerprint"],
            values! {
                count: col("insight_errors.count") + db::excluded("count"),
                message: db::excluded("message"),
                updated_at: db::excluded("updated_at"),
            },
        )
        .await?;

    Ok(())
}

/// Deletes counts older than `days` days. Returns the rows deleted.
pub async fn prune(days: i64) -> laravel::Result<u64> {
    let cutoff = now() - days * 86_400;
    let mut deleted = 0;
    for table in ["insight_requests", "insight_queries", "insight_jobs"] {
        deleted += db::table(table).filter(col("bucket").lt(cutoff)).delete().await?;
    }
    let cutoff = laravel::now().minus(days.days()).timestamp();
    deleted += db::table("insight_errors")
        .filter(col("updated_at").lt(cutoff))
        .delete()
        .await?;

    Ok(deleted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals_and_lists_count_as_one_query() {
        assert_eq!(
            normalize("select *  from pages\n where id = 42 and slug = 'it''s' and x in (?, ?, ?)"),
            "select * from pages where id = ? and slug = ? and x in (?)"
        );
        assert_eq!(
            normalize("select * from t2 where a = $1 and b = $2"),
            "select * from t2 where a = ? and b = ?"
        );
    }

    #[test]
    fn buckets_are_five_minutes() {
        assert_eq!(bucket(1_000_000_123), 1_000_000_123 - 1_000_000_123 % 300);
        assert_eq!(bucket(600), 600);
        assert_eq!(bucket(899), 600);
    }
}
