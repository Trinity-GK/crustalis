use laravel::config::Section;

/// When the scheduled maintenance runs, as five-field cron expressions in UTC (`minute hour day
/// month weekday`). Set one to `off` to disable it. The defaults:
///
/// | Setting | Default | Task |
/// | --- | --- | --- |
/// | `SCHEDULE_PRUNE` | `0 3 * * *` (03:00 daily) | Empty the 30-day page trash, prune the audit log |
/// | `SCHEDULE_BACKUP` | `30 3 * * *` (03:30 daily) | Back up the database to `BACKUP_DISK` |
/// | `SCHEDULE_QUEUE_FLUSH` | `0 0 * * 0` (Sundays) | Forget failed jobs older than 30 days |
/// | `SCHEDULE_PUBLISH` | `* * * * *` (every minute) | Refresh the site's caches when a scheduled page goes live |
/// | `SCHEDULE_HEARTBEAT` | `*/5 * * * *` (every 5 minutes) | Ping `HEARTBEAT_URL`, only when it's set |
///
/// The scheduler is safe to run on as many servers as you like (`schedule:work` as a service, or
/// `schedule:run` every minute from cron, a Kubernetes CronJob or your platform's scheduler, or
/// `SCHEDULE_IN_SERVER` on the admin): every
/// task runs on one runner only and never overlaps itself, coordinated through the shared cache.
#[derive(Debug, Clone, Section)]
pub struct ScheduleConfig {
    /// Runs the scheduled tasks from the admin's server process, instead of a scheduler of its own.
    #[env("SCHEDULE_IN_SERVER", default = false)]
    pub in_server: bool,

    #[env("SCHEDULE_PRUNE", default = "0 3 * * *")]
    pub prune: String,

    #[env("SCHEDULE_BACKUP", default = "30 3 * * *")]
    pub backup: String,

    #[env("SCHEDULE_QUEUE_FLUSH", default = "0 0 * * 0")]
    pub queue_flush: String,

    #[env("SCHEDULE_PUBLISH", default = "* * * * *")]
    pub publish: String,

    #[env("SCHEDULE_HEARTBEAT", default = "*/5 * * * *")]
    pub heartbeat: String,

    /// Asks for the newest CMS release (`cms:check-updates`); `off` stops it.
    #[env("SCHEDULE_UPDATE_CHECK", default = "40 4 * * *")]
    pub update_check: String,
}

impl ScheduleConfig {
    /// The task's cron expression, or `None` when it's switched off.
    pub fn when(expression: &str) -> Option<&str> {
        let expression = expression.trim();

        (!expression.is_empty() && !expression.eq_ignore_ascii_case("off")).then_some(expression)
    }
}
