//! What the admin and health checks can say about the queue whatever its driver. Failed jobs always
//! land in the `failed_jobs` table; jobs still waiting are only countable in the database driver's
//! `jobs` table (Redis and SQS keep them elsewhere).

use laravel::config::queue::Queue;
use laravel::db;

/// Jobs waiting to run, or `None` when the queue driver doesn't keep them in the database.
pub async fn pending() -> laravel::Result<Option<u64>> {
    let driver = laravel::config().section::<Queue>().default.clone();

    match driver.as_str() {
        "database" => Ok(Some(db::table("jobs").count().await?)),
        _ => Ok(None),
    }
}

pub async fn failed() -> laravel::Result<u64> {
    db::table("failed_jobs").count().await
}
