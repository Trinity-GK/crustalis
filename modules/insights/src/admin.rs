//! Admin → System → Insights: requests, slow queries, the queue, scheduled tasks and errors over
//! the last hour, day or week, and the log on its own page. Totals are added up here rather than in
//! SQL, so they read the same on SQLite, PostgreSQL and MySQL (whose `SUM` types differ).

use std::collections::HashMap;

use laravel::db::{self, FromRow, col};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry as Audit;
use cms_kernel::support::queue_info;

use crate::logs;
use crate::recorder::{self, BUCKET_SECONDS};

/// Rows of one table read for a page at most; past this the oldest are left out.
const MAX_ROWS: u64 = 200_000;

/// Routes, queries and jobs listed at most, the costliest first.
const LISTED: usize = 20;

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, Enum, TS, PartialEq, Eq)]
#[ts(export, rename = "InsightRange")]
pub enum Range {
    #[serde(rename = "1h")]
    Hour,
    #[default]
    #[serde(rename = "24h")]
    Day,
    #[serde(rename = "7d")]
    Week,
}

impl Range {
    fn seconds(self) -> i64 {
        match self {
            Range::Hour => 3_600,
            Range::Day => 86_400,
            Range::Week => 7 * 86_400,
        }
    }
}

#[laravel::query]
pub struct Filter {
    #[default]
    pub range: Range,
}

#[derive(FromRow)]
struct RequestRow {
    bucket: i64,
    method: String,
    route: String,
    count: i64,
    failed: i64,
    slow: i64,
    total_ms: i64,
    max_ms: i64,
}

#[derive(FromRow)]
struct QueryRow {
    fingerprint: String,
    sql: String,
    location: String,
    count: i64,
    total_ms: i64,
    max_ms: i64,
}

#[derive(FromRow)]
struct JobRow {
    job: String,
    queue: String,
    processed: i64,
    failed: i64,
    total_ms: i64,
    max_ms: i64,
}

#[derive(Debug, Clone, Serialize, TS, FromRow)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "InsightTask")]
pub struct Task {
    pub task: String,
    pub runs: i64,
    pub failures: i64,
    pub last_status: String,
    pub last_duration_ms: i64,
    pub last_error: Option<String>,
    #[ts(type = "string | null")]
    pub last_run_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, TS, FromRow)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "InsightError")]
pub struct Failure {
    pub id: u64,
    pub kind: String,
    pub message: String,
    pub location: String,
    pub count: i64,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// One route, query or job with its totals over the range.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "InsightLine")]
pub struct Line {
    pub label: String,
    /// The method of a route, the code location of a query, the queue of a job.
    pub detail: String,
    pub count: i64,
    pub failed: i64,
    pub slow: i64,
    pub average_ms: i64,
    pub max_ms: i64,
    pub total_ms: i64,
}

/// Requests in one bucket, for the chart.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "InsightPoint")]
pub struct Point {
    #[ts(type = "number")]
    pub at: i64,
    pub count: i64,
    pub failed: i64,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "InsightSummary")]
pub struct Summary {
    pub requests: i64,
    pub failed: i64,
    pub slow: i64,
    pub average_ms: i64,
    pub jobs: i64,
    pub failed_jobs: i64,
    /// Jobs waiting now, or `None` when the queue driver doesn't say.
    #[ts(type = "number | null")]
    pub pending: Option<u64>,
    #[ts(type = "number")]
    pub failed_total: u64,
}

pub async fn index(Query(filter): Query<Filter>) -> laravel::Result<Page> {
    recorder::flush().await?;

    let range = filter.range;
    let since = recorder::bucket(laravel::now().timestamp().as_second() - range.seconds());

    let requests: Vec<RequestRow> = db::table("insight_requests")
        .filter(col("bucket").ge(since))
        .order_by(col("bucket").desc())
        .limit(MAX_ROWS)
        .get()
        .await?;
    let queries: Vec<QueryRow> = db::table("insight_queries")
        .filter(col("bucket").ge(since))
        .order_by(col("bucket").desc())
        .limit(MAX_ROWS)
        .get()
        .await?;
    let jobs: Vec<JobRow> = db::table("insight_jobs")
        .filter(col("bucket").ge(since))
        .order_by(col("bucket").desc())
        .limit(MAX_ROWS)
        .get()
        .await?;
    let tasks: Vec<Task> = db::table("insight_tasks").order_by(col("task").asc()).get().await?;
    let errors: Vec<Failure> = db::table("insight_errors")
        .order_by(col("updated_at").desc())
        .limit(50)
        .get()
        .await?;

    let mut summary = Summary {
        pending: queue_info::pending().await?,
        failed_total: queue_info::failed().await?,
        ..Summary::default()
    };
    let mut total_ms = 0;
    for row in &requests {
        summary.requests += row.count;
        summary.failed += row.failed;
        summary.slow += row.slow;
        total_ms += row.total_ms;
    }
    summary.average_ms = average(total_ms, summary.requests);
    for row in &jobs {
        summary.jobs += row.processed;
        summary.failed_jobs += row.failed;
    }

    Ok(inertia::render(
        "admin/insights/Index",
        props! {
            range,
            summary,
            "chart" => chart(&requests, since, range),
            "routes" => routes(&requests),
            "queries" => slow_queries(&queries),
            "jobs" => job_lines(&jobs),
            tasks,
            errors,
            "slowRequestMs" => laravel::config().section::<crate::InsightsConfig>().slow_request_ms,
            "slowQueryMs" => laravel::config().section::<crate::InsightsConfig>().slow_query_ms,
            "keepDays" => laravel::config().section::<crate::InsightsConfig>().keep_days,
        },
    ))
}

fn average(total: i64, count: i64) -> i64 {
    match count {
        0 => 0,
        count => total / count,
    }
}

fn chart(rows: &[RequestRow], since: i64, range: Range) -> Vec<Point> {
    // An hour is shown in five-minute bars; a day in hours; a week in six-hour bars.
    let step = match range {
        Range::Hour => BUCKET_SECONDS,
        Range::Day => 3_600,
        Range::Week => 6 * 3_600,
    };
    let start = since - since.rem_euclid(step);
    let now = laravel::now().timestamp().as_second();
    let mut points: Vec<Point> = (0..)
        .map(|index| start + index * step)
        .take_while(|at| *at <= now)
        .map(|at| Point {
            at,
            count: 0,
            failed: 0,
        })
        .collect();
    for row in rows {
        let index = usize::try_from((row.bucket - start) / step).unwrap_or(usize::MAX);
        if let Some(point) = points.get_mut(index) {
            point.count += row.count;
            point.failed += row.failed;
        }
    }
    points
}

fn costliest(mut lines: Vec<Line>) -> Vec<Line> {
    lines.sort_unstable_by(|a, b| b.total_ms.cmp(&a.total_ms).then_with(|| a.label.cmp(&b.label)));
    lines.truncate(LISTED);
    lines
}

fn routes(rows: &[RequestRow]) -> Vec<Line> {
    let mut by_route: HashMap<(&str, &str), Line> = HashMap::new();
    for row in rows {
        let line = by_route
            .entry((row.route.as_str(), row.method.as_str()))
            .or_insert_with(|| Line {
                label: row.route.clone(),
                detail: row.method.clone(),
                count: 0,
                failed: 0,
                slow: 0,
                average_ms: 0,
                max_ms: 0,
                total_ms: 0,
            });
        line.count += row.count;
        line.failed += row.failed;
        line.slow += row.slow;
        line.total_ms += row.total_ms;
        line.max_ms = line.max_ms.max(row.max_ms);
    }
    costliest(finish(by_route.into_values()))
}

fn slow_queries(rows: &[QueryRow]) -> Vec<Line> {
    let mut by_query: HashMap<&str, Line> = HashMap::new();
    for row in rows {
        let line = by_query.entry(row.fingerprint.as_str()).or_insert_with(|| Line {
            label: row.sql.clone(),
            detail: row.location.clone(),
            count: 0,
            failed: 0,
            slow: 0,
            average_ms: 0,
            max_ms: 0,
            total_ms: 0,
        });
        line.count += row.count;
        line.slow += row.count;
        line.total_ms += row.total_ms;
        line.max_ms = line.max_ms.max(row.max_ms);
    }
    costliest(finish(by_query.into_values()))
}

fn job_lines(rows: &[JobRow]) -> Vec<Line> {
    let mut by_job: HashMap<(&str, &str), Line> = HashMap::new();
    for row in rows {
        let line = by_job
            .entry((row.job.as_str(), row.queue.as_str()))
            .or_insert_with(|| Line {
                label: row.job.clone(),
                detail: row.queue.clone(),
                count: 0,
                failed: 0,
                slow: 0,
                average_ms: 0,
                max_ms: 0,
                total_ms: 0,
            });
        line.count += row.processed;
        line.failed += row.failed;
        line.total_ms += row.total_ms;
        line.max_ms = line.max_ms.max(row.max_ms);
    }
    costliest(finish(by_job.into_values()))
}

fn finish(lines: impl Iterator<Item = Line>) -> Vec<Line> {
    lines
        .map(|mut line| {
            line.average_ms = average(line.total_ms, line.count);
            line
        })
        .collect()
}

/// `/admin/insights/logs`: one day of the app's log file.
pub async fn logs(Query(filter): Query<logs::Filter>) -> laravel::Result<Page> {
    let days = logs::days();
    let day = filter.day.clone().or_else(|| days.first().cloned());
    let entries = logs::read(&logs::Filter {
        day: day.clone(),
        ..filter.clone()
    })
    .await?;

    Ok(inertia::render(
        "admin/insights/Logs",
        props! {
            "written" => logs::written(),
            days,
            day,
            "level" => filter.level.unwrap_or_else(|| "info".to_owned()),
            "search" => filter.search.unwrap_or_default(),
            entries,
            "shown" => logs::SHOWN,
        },
    ))
}

/// Marks a kind of error as dealt with: it leaves the list, and comes back if it happens again.
pub async fn resolve(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let kind: Option<String> = db::table("insight_errors")
        .filter(col("id").eq(id))
        .value("kind")
        .await?;
    let Some(kind) = kind else {
        laravel::abort!(404);
    };
    db::table("insight_errors").filter(col("id").eq(id)).delete().await?;
    Audit::new(
        "insights.error_resolved",
        format!("Marked an error as resolved: {kind}"),
    )
    .by(user.id)
    .record()
    .await;
    inertia::flash("toast", "Marked as resolved.")?;

    Ok(Redirect::back())
}
