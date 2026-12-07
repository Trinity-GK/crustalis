//! `/health`: a detailed readiness check for monitoring (database, queue, storage). `/up` stays the
//! cheap liveness probe. When `HEALTH_TOKEN` is set, `/health` requires it as a bearer token;
//! without one, it isn't served at all, since the details are for operators only.

use laravel::cache;
use laravel::config::Section;
use laravel::db;
use laravel::prelude::*;
use laravel::storage;
use serde_json::{Value, json};

use crate::config::cms::Cms;
use crate::support::queue_info;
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
        let pending = queue_info::pending().await?;
        let failed = queue_info::failed().await?;
        let status = if failed > config.max_failed_jobs {
            "degraded"
        } else {
            "ok"
        };

        Ok(json!({ "status": status, "pending": pending, "failed": failed }))
    })
    .await;

    // Rate limits, scheduler locks and the page cache live in the cache, so every instance must reach it.
    let cache = check(async {
        let key = format!("health-check:{}", laravel::str::random(8));
        cache::put(&key, "ok", 10.seconds()).await?;
        let read: Option<String> = cache::pull(&key).await?;
        if read.as_deref() != Some("ok") {
            return Err(laravel::Error::msg("the cache didn't return what was stored"));
        }

        Ok(json!({ "store": laravel::config().section::<laravel::config::cache::Cache>().default }))
    })
    .await;

    // Uploads go to the media disk, which all instances share...
    let storage = check(async {
        let name = laravel::config().section::<Cms>().media_disk.clone();
        let disk = storage::disk(&name)?;
        let path = format!(".health-check-{}", laravel::str::random(8));
        disk.put(&path, "ok").await?;
        disk.delete(&path).await?;

        Ok(json!({ "disk": name }))
    })
    .await;

    let statuses =
        [&database, &cache, &queue, &storage].map(|check| check["status"].as_str().unwrap_or("down").to_owned());
    let overall = if statuses.iter().any(|status| status == "down") {
        "down"
    } else if statuses.iter().any(|status| status == "degraded") {
        "degraded"
    } else {
        "ok"
    };

    let body = json!({
        "status": overall,
        "checks": { "database": database, "cache": cache, "queue": queue, "storage": storage },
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
