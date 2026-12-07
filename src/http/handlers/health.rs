//! `/health`: a detailed readiness check for monitoring (database, queue, storage). `/up` stays the
//! cheap liveness probe. When `HEALTH_TOKEN` is set, `/health` requires it as a bearer token;
//! without one, it isn't served at all, since the details are for operators only.

use laravel::config::Section;
use laravel::db;
use laravel::prelude::*;
use laravel::storage;
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Debug, Clone, Section)]
pub struct HealthConfig {
    #[env("HEALTH_TOKEN")]
    pub token: Option<String>,

    /// Failed jobs above this count mark the queue as degraded.
    #[env("HEALTH_MAX_FAILED_JOBS", default = 10)]
    pub max_failed_jobs: u64,
}

pub async fn show(config: Section<HealthConfig>, request: Request) -> laravel::Result<Response> {
    let Some(expected) = config.token.as_deref().filter(|token| !token.is_empty()) else {
        laravel::abort!(404);
    };

    let authorized = request
        .bearer_token()
        .is_some_and(|given| constant_time_eq::constant_time_eq(given.as_bytes(), expected.as_bytes()));
    laravel::abort_unless(authorized, 401)?;

    let database = check(async { db::table("migrations").count().await.map(|_| json!({})) }).await;

    let queue = check(async {
        let pending = db::table("jobs").count().await?;
        let failed = db::table("failed_jobs").count().await?;
        let status = if failed > config.max_failed_jobs {
            "degraded"
        } else {
            "ok"
        };

        Ok(json!({ "status": status, "pending": pending, "failed": failed }))
    })
    .await;

    let storage = check(async {
        let disk = storage::disk("local")?;
        disk.put(".health-check", "ok").await?;
        disk.delete(".health-check").await?;

        Ok(json!({}))
    })
    .await;

    let statuses = [&database, &queue, &storage].map(|check| check["status"].as_str().unwrap_or("down").to_owned());
    let overall = if statuses.iter().any(|status| status == "down") {
        "down"
    } else if statuses.iter().any(|status| status == "degraded") {
        "degraded"
    } else {
        "ok"
    };

    let body = json!({
        "status": overall,
        "checks": { "database": database, "queue": queue, "storage": storage },
    });

    let code = if overall == "down" {
        StatusCode::SERVICE_UNAVAILABLE
    } else {
        StatusCode::OK
    };

    Ok(Json(body)
        .into_response()
        .with_status(code)
        .with_header("cache-control", "no-store"))
}

async fn check(probe: impl Future<Output = laravel::Result<Value>>) -> Value {
    let started = Instant::now();

    match probe.await {
        Ok(mut details) => {
            if details.get("status").is_none() {
                details["status"] = json!("ok");
            }
            details["ms"] = json!(started.elapsed().as_millis());
            details
        }
        Err(error) => {
            laravel::report(error);
            json!({ "status": "down", "ms": started.elapsed().as_millis() })
        }
    }
}
