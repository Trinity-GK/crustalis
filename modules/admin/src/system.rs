//! The admin "System" area: queue health and failed jobs (retry or discard), and database backups.
//! Retrying and discarding run this binary's own `queue:retry` / `queue:forget` commands, the same
//! code path an operator would use from a shell.

use laravel::db::{self, FromRow};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::process;
use laravel::storage::FileResponse;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use cms_kernel::models::{Permission, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::{backups, deployment_checks, queue_info};
use ts_rs::TS;

#[derive(FromRow)]
struct FailedJobRow {
    job_id: String,
    queue: String,
    payload: String,
    error: String,
    failed_at: Timestamp,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
struct FailedJob {
    job_id: String,
    /// What the job was, for people: "Send email" for `app::jobs::SendEmail`.
    name: Option<String>,
    queue: String,
    error: String,
    #[ts(type = "string")]
    failed_at: Timestamp,
}

/// The job's name from its payload: the queue's display name, or the last part of its type,
/// split into words.
fn job_name(payload: &str) -> Option<String> {
    let payload: serde_json::Value = serde_json::from_str(payload).ok()?;
    if let Some(name) = payload["display_name"].as_str() {
        return Some(name.to_owned());
    }
    let job = payload["job"].as_str()?.rsplit("::").next()?;
    let mut words = String::new();
    for (index, letter) in job.chars().enumerate() {
        if letter.is_uppercase() && index > 0 {
            words.push(' ');
            words.extend(letter.to_lowercase());
        } else {
            words.push(letter);
        }
    }
    Some(words.replace('_', " "))
}

/// Off-site backup at a glance: where to, whether encrypted, and how the last upload went.
async fn offsite() -> serde_json::Value {
    let config = backups::config();
    let Some(disk) = config.offsite() else {
        return serde_json::Value::Null;
    };

    json!({
        "disk": disk,
        "encrypted": matches!(config.key(), Ok(Some(_))),
        "last": backups::offsite_status().await,
    })
}

pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    authorize(&user).await?;

    let pending = queue_info::pending().await?;
    let failed_count = queue_info::failed().await?;

    let failed: Vec<FailedJobRow> = db::table("failed_jobs")
        .order_by(db::col("failed_at").desc())
        .limit(50)
        .get()
        .await?;

    let failed: Vec<FailedJob> = failed
        .into_iter()
        .map(|job| FailedJob {
            name: job_name(&job.payload),
            error: job.error.lines().next().unwrap_or_default().chars().take(300).collect(),
            job_id: job.job_id,
            queue: job.queue,
            failed_at: job.failed_at,
        })
        .collect();

    Ok(inertia::render(
        "admin/System",
        props! {
            "queue" => json!({ "pending": pending, "failed": failed_count }),
            failed,
            "backups" => backups::list().await?,
            "offsite" => offsite().await,
            "version" => env!("CARGO_PKG_VERSION"),
            "update" => cms_kernel::support::updates::status().await?,
            "checks" => deployment_checks::module_checks(&laravel::config()),
        },
    ))
}

pub async fn retry(
    Authenticated(user): Authenticated<User>,
    Params(job_id): Params<String>,
) -> laravel::Result<Redirect> {
    authorize(&user).await?;
    run_queue_command("queue:retry", &job_id).await?;

    Entry::new("system.job_retried", format!("Retried failed job {job_id}"))
        .by(user.id)
        .record()
        .await;

    inertia::flash("toast", "Job queued again.")?;

    Ok(Redirect::back())
}

pub async fn forget(
    Authenticated(user): Authenticated<User>,
    Params(job_id): Params<String>,
) -> laravel::Result<Redirect> {
    authorize(&user).await?;
    run_queue_command("queue:forget", &job_id).await?;

    Entry::new("system.job_forgotten", format!("Discarded failed job {job_id}"))
        .by(user.id)
        .record()
        .await;

    inertia::flash("toast", "Failed job discarded.")?;

    Ok(Redirect::back())
}

pub async fn backup(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    authorize(&user).await?;

    let name = backups::run().await?;

    Entry::new("system.backup_created", format!("Created backup {name}"))
        .by(user.id)
        .record()
        .await;

    inertia::flash("toast", "Backup created.")?;

    Ok(Redirect::back())
}

pub async fn download(
    Authenticated(user): Authenticated<User>,
    Params(name): Params<String>,
) -> laravel::Result<FileResponse> {
    authorize(&user).await?;

    let Some(response) = backups::download(&name) else {
        laravel::abort!(404);
    };
    let response = response?;

    Entry::new("system.backup_downloaded", format!("Downloaded backup {name}"))
        .by(user.id)
        .record()
        .await;

    Ok(response.name(name))
}

async fn authorize(user: &User) -> laravel::Result<()> {
    laravel::abort_unless(user.can_do_everywhere(Permission::SystemManage).await?, 403)
}

/// Job IDs are UUIDs; anything else never reaches the process...
async fn run_queue_command(command: &str, job_id: &str) -> laravel::Result<()> {
    laravel::abort_unless(
        !job_id.is_empty() && job_id.len() <= 64 && job_id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'),
        404,
    )?;

    let binary = std::env::current_exe()?;

    let binary = binary.to_string_lossy().to_string();

    process::run([binary.as_str(), command, job_id])
        .await?
        .ensure_successful()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::job_name;

    #[test]
    fn failed_jobs_are_named_for_people() {
        assert_eq!(
            job_name(r#"{"job":"app::jobs::SendNewsletter","data":{}}"#).as_deref(),
            Some("Send newsletter")
        );
        assert_eq!(
            job_name(r#"{"job":"x::Y","display_name":"Publish workflow","data":{}}"#).as_deref(),
            Some("Publish workflow")
        );
        assert_eq!(job_name("not json"), None);
    }
}
