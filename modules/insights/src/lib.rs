//! How the site is running: slow requests and queries, the queue, scheduled tasks, errors and the
//! log, for staff with `insights.view` under Admin → System → Insights, and as Prometheus metrics at
//! `/metrics` for monitors holding the `/health` token (see `recorder` for what's counted and what
//! never is). A scheduled task that starts failing tells admins.
//! Off with `INSIGHTS_ENABLED=false`, removed with `npm run module:remove insights`.

pub mod admin;
pub mod logs;
pub mod metrics;
pub mod recorder;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::console::{Console, command};
use laravel::http::MiddlewareGroup;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::Permission;
use cms_kernel::modules::Module;
use cms_kernel::notices::{self, Audience, Kind, Notice};
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Insights = Insights;

pub struct Insights;

/// Staff need this for Admin → System → Insights; admins hold it already.
pub const VIEW: Permission = Permission::Module("insights.view");

/// A scheduled task failed after running fine.
pub const TASK_FAILED: &str = "insights.task_failed";

const NOTICES: &[Kind] = &[Kind::new(TASK_FAILED, "A scheduled task started failing")];

#[derive(Debug, Clone, Section)]
pub struct InsightsConfig {
    /// Whether requests, queries, jobs, tasks and errors are counted and shown.
    #[env("INSIGHTS_ENABLED", default = true)]
    pub enabled: bool,
    /// A request taking at least this long counts as slow.
    #[env("INSIGHTS_SLOW_REQUEST_MS", default = 1000)]
    pub slow_request_ms: i64,
    /// Queries taking at least this long are kept; faster ones aren't counted at all.
    #[env("INSIGHTS_SLOW_QUERY_MS", default = 100)]
    pub slow_query_ms: i64,
    /// How often each process writes what it counted.
    #[env("INSIGHTS_FLUSH_SECONDS", default = 10)]
    pub flush_seconds: i64,
    /// Counts and errors older than this are deleted by `insights:prune`.
    #[env("INSIGHTS_KEEP_DAYS", default = 7)]
    pub keep_days: i64,
}

impl Module for Insights {
    fn name(&self) -> &'static str {
        "insights"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<InsightsConfig>().enabled
    }

    /// Every request, query and job is recorded; only the admin shows them.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &[
            "insight_errors",
            "insight_jobs",
            "insight_queries",
            "insight_requests",
            "insight_tasks",
        ]
    }

    fn booted<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async { recorder::listen_for_queries() })
    }

    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new().with(recorder::record_requests)
    }

    fn report(&self, error: &laravel::Error) {
        if !laravel::config().section::<InsightsConfig>().enabled || !error.status().is_server_error() {
            return;
        }
        let failure = recorder::Failure::of(error);
        let save = async move {
            // Recording an error must never fail anything; a lost one is only logged.
            if let Err(error) = recorder::record_error(failure).await {
                tracing::warn!(%error, "an error couldn't be recorded in insights");
            }
        };
        match laravel::context::Context::current() {
            Some(_) => drop(laravel::task::spawn(save)),
            None => drop(tokio::spawn(save)),
        }
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        // On both services, like `/health`, with the same token.
        route.get("/metrics", metrics::show);

        if role.serves_admin() {
            route
                .prefix("/admin/insights")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(VIEW),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.get("/logs", admin::logs);
                    route.delete("/errors/{id}", admin::resolve);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(VIEW, "View insights and the log")]
    }

    fn notices(&self) -> &'static [Kind] {
        NOTICES
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<InsightsConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

/// Tells admins a scheduled task that was passing has failed.
pub async fn notify_task_failed(task: &str) {
    notices::send(
        Notice::new(
            TASK_FAILED,
            Audience::Permission(VIEW),
            "The scheduled task “:task” failed",
        )
        .with("task", task.to_owned())
        .link("/admin/insights"),
    )
    .await;
}

/// Deletes counts and errors older than `INSIGHTS_KEEP_DAYS` (scheduled with the kernel's
/// `cms:prune`, at `SCHEDULE_PRUNE`).
#[command("insights:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let days = laravel::config().section::<InsightsConfig>().keep_days.max(1);
    let deleted = recorder::prune(days).await?;

    console.info(format!("Deleted {deleted} old insight row(s)."));

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    if !config.section::<InsightsConfig>().enabled {
        return;
    }
    let times = config.section::<ScheduleConfig>();
    if let Some(expression) = ScheduleConfig::when(&times.prune) {
        schedule
            .command("insights:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
