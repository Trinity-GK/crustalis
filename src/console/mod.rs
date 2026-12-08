mod create_admin;
mod doctor;
mod inspire;
mod maintenance;

use laravel::config::Config;
use laravel::schedule::{self, Schedule};

use crate::config::schedule::ScheduleConfig;

/// Times come from `SCHEDULE_*` settings (see `ScheduleConfig`). Each task runs on one runner and
/// never overlaps itself, so any number of schedulers may run (one per server, or a platform cron).
#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let times = config.section::<ScheduleConfig>();

    let tasks = [
        ("cms:prune", &times.prune),
        ("backup:run", &times.backup),
        ("queue:flush --hours=720", &times.queue_flush),
        ("pages:publish-scheduled", &times.publish),
    ];

    for (command, expression) in tasks {
        if let Some(expression) = ScheduleConfig::when(expression) {
            schedule
                .command(command)
                .cron(expression)
                .on_one_runner()
                .without_overlapping();
        }
    }
}
