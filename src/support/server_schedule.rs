//! Runs the scheduled tasks from the admin's server process (`SCHEDULE_IN_SERVER`), so a small site
//! doesn't pay for a scheduler that sits in memory all day to start a short command each minute.

use std::process::Stdio;
use std::sync::atomic::{AtomicI64, Ordering};

use laravel::config::Config;
use laravel::config::logging::LogFormat;
use laravel::prelude::*;
use laravel::task::Ticks;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{ChildStderr, Command};

use crate::config::cms::Cms;
use crate::config::schedule::ScheduleConfig;

pub const TICK: &str = "run-schedule";

pub fn register(ticks: &mut Ticks, config: &Config) {
    if !runs_here(config) {
        return;
    }
    ticks
        .every(5.seconds(), run_each_minute)
        .name(TICK)
        .when(|host| host.is_server());
}

/// Only where the admin is served, so the public site's servers stay out of it.
pub fn runs_here(config: &Config) -> bool {
    config.section::<ScheduleConfig>().in_server && config.section::<Cms>().role().answers_admin()
}

async fn run_each_minute() -> laravel::Result<()> {
    static LAST_MINUTE: AtomicI64 = AtomicI64::new(0);

    let minute = laravel::now().timestamp().as_second().div_euclid(60);
    if LAST_MINUTE.swap(minute, Ordering::Relaxed) == minute {
        return Ok(());
    }

    let json = laravel::config().logging.format == LogFormat::Json;

    // Its log lines go to stderr; what it prints for people would only clutter the server's log...
    let mut run = Command::new(std::env::current_exe()?)
        .args(["schedule:run", "--no-interaction", "--silent-when-idle", "--quiet"])
        .current_dir(&laravel::config().app.base_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(if json { Stdio::piped() } else { Stdio::inherit() })
        .spawn()?;
    let printed = run.stderr.take();

    // A backup can take longer than a minute, and must not hold up the next minute's tasks...
    tokio::spawn(async move {
        if let Some(printed) = printed {
            relay(printed).await;
        }
        if let Err(error) = run.wait().await {
            tracing::error!(%error, "Couldn't wait for the scheduled tasks");
        }
    });

    Ok(())
}

/// Passes the tasks' log lines on, and logs what their commands print ("Backup … created."), which
/// a collector of JSON lines would otherwise take for errors. A failure is logged by the framework.
async fn relay(printed: ChildStderr) {
    let mut lines = BufReader::new(printed).split(b'\n');

    while let Ok(Some(line)) = lines.next_segment().await {
        let line = String::from_utf8_lossy(&line);
        let line = line.trim_end();

        if is_log_line(line) {
            eprintln!("{line}");
        } else if !line.is_empty() {
            tracing::info!("{line}");
        }
    }
}

pub fn is_log_line(line: &str) -> bool {
    serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(line).is_ok()
}
