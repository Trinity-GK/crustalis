//! `/metrics`: the last complete five-minute bucket and the queue, in Prometheus' text format, for
//! callers `/health` lets in (`HEALTH_TOKEN` or `HEALTH_ALLOWED_IPS`). Values are gauges over that
//! bucket, so a scrape every 15 seconds or every 5 minutes reads the same numbers.

use std::fmt::Write as _;

use laravel::config::Section;
use laravel::db::{self, FromRow, col};
use laravel::prelude::*;

use cms_kernel::http::handlers::health::{HealthConfig, authorize};
use cms_kernel::support::queue_info;

use crate::recorder::{self, BUCKET_SECONDS};

#[derive(FromRow)]
struct RequestRow {
    method: String,
    route: String,
    count: i64,
    failed: i64,
    slow: i64,
    total_ms: i64,
}

#[derive(FromRow)]
struct JobRow {
    job: String,
    queue: String,
    processed: i64,
    failed: i64,
}

pub async fn show(config: Section<HealthConfig>, request: Request) -> laravel::Result<Response> {
    authorize(&config, &request)?;
    recorder::flush().await?;

    let bucket = recorder::bucket(laravel::now().timestamp().as_second()) - BUCKET_SECONDS;
    let requests: Vec<RequestRow> = db::table("insight_requests")
        .filter(col("bucket").eq(bucket))
        .order_by("route")
        .get()
        .await?;
    let jobs: Vec<JobRow> = db::table("insight_jobs")
        .filter(col("bucket").eq(bucket))
        .order_by("job")
        .get()
        .await?;
    let errors = db::table("insight_errors")
        .filter(col("updated_at").ge(laravel::now().minus(1.hours()).timestamp()))
        .count()
        .await?;

    let mut body = String::new();
    gauge(
        &mut body,
        "cms_requests",
        "Requests in the last complete five minutes, by route.",
    );
    for row in &requests {
        let _ = writeln!(body, "cms_requests{} {}", labels(&row.method, &row.route), row.count);
    }
    gauge(
        &mut body,
        "cms_requests_failed",
        "Requests that ended in a server error.",
    );
    for row in &requests {
        let _ = writeln!(
            body,
            "cms_requests_failed{} {}",
            labels(&row.method, &row.route),
            row.failed
        );
    }
    gauge(
        &mut body,
        "cms_requests_slow",
        "Requests slower than INSIGHTS_SLOW_REQUEST_MS.",
    );
    for row in &requests {
        let _ = writeln!(
            body,
            "cms_requests_slow{} {}",
            labels(&row.method, &row.route),
            row.slow
        );
    }
    gauge(
        &mut body,
        "cms_request_seconds_total",
        "Time spent on requests, in seconds.",
    );
    for row in &requests {
        let _ = writeln!(
            body,
            "cms_request_seconds_total{} {:.3}",
            labels(&row.method, &row.route),
            row.total_ms as f64 / 1000.0
        );
    }
    gauge(
        &mut body,
        "cms_jobs_processed",
        "Queued job attempts that ended, by job.",
    );
    for row in &jobs {
        let _ = writeln!(
            body,
            "cms_jobs_processed{{job=\"{}\",queue=\"{}\"}} {}",
            escape(&row.job),
            escape(&row.queue),
            row.processed
        );
    }
    gauge(
        &mut body,
        "cms_jobs_failed",
        "Queued jobs that failed for good, by job.",
    );
    for row in &jobs {
        let _ = writeln!(
            body,
            "cms_jobs_failed{{job=\"{}\",queue=\"{}\"}} {}",
            escape(&row.job),
            escape(&row.queue),
            row.failed
        );
    }
    if let Some(pending) = queue_info::pending().await? {
        gauge(&mut body, "cms_queue_pending", "Jobs waiting to run.");
        let _ = writeln!(body, "cms_queue_pending {pending}");
    }
    gauge(&mut body, "cms_queue_failed", "Jobs in the failed jobs table.");
    let _ = writeln!(body, "cms_queue_failed {}", queue_info::failed().await?);
    gauge(
        &mut body,
        "cms_error_kinds_last_hour",
        "Kinds of server error seen in the last hour.",
    );
    let _ = writeln!(body, "cms_error_kinds_last_hour {errors}");

    Ok(body
        .into_response()
        .with_header("content-type", "text/plain; version=0.0.4; charset=utf-8")
        .with_header("cache-control", "no-store"))
}

fn gauge(body: &mut String, name: &str, help: &str) {
    let _ = writeln!(body, "# HELP {name} {help}\n# TYPE {name} gauge");
}

fn labels(method: &str, route: &str) -> String {
    format!("{{method=\"{}\",route=\"{}\"}}", escape(method), escape(route))
}

/// A label value with `\`, `"` and newlines escaped, as the format asks.
fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}
