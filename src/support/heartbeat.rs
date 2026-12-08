//! A dead man's switch for the scheduler: with `HEARTBEAT_URL` set, `heartbeat:ping` runs every
//! few minutes (`SCHEDULE_HEARTBEAT`) and requests that URL. Monitors like Better Stack, Healthchecks.io,
//! Cronitor or UptimeRobot's heartbeat monitors raise an alert when the pings stop, which catches a
//! scheduler that died, so backups and scheduled publishing stopped too.

use laravel::config::Section;
use laravel::http::client;
use laravel::prelude::*;

#[derive(Debug, Clone, Section)]
pub struct HeartbeatConfig {
    /// The monitor's ping URL. It's a secret of sorts: anyone with it can fake a heartbeat.
    #[env("HEARTBEAT_URL")]
    pub url: Option<String>,
}

impl HeartbeatConfig {
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref().map(str::trim).filter(|url| !url.is_empty())
    }
}

/// Pings the monitor; `false` when there's none configured.
pub async fn ping() -> laravel::Result<bool> {
    let config = laravel::config().section::<HeartbeatConfig>().clone();
    let Some(url) = config.url() else {
        return Ok(false);
    };

    client::get(url)
        .timeout(10.seconds())
        .ensure_successful()
        .await
        // The URL holds the monitor's token; keep it out of the logs.
        .map_err(|error| laravel::Error::msg(format!("the heartbeat ping failed ({})", kind(&error))))?;

    Ok(true)
}

fn kind(error: &client::Error) -> String {
    match error {
        client::Error::Status(response) => format!("HTTP {}", response.status().as_u16()),
        client::Error::Connection(_) => "no response".to_owned(),
        _ => "invalid request".to_owned(),
    }
}
