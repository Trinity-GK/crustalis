use laravel::cache;
use laravel::console::{Console, command};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::http::handlers::admin::{audit_logs, trashed_pages};
use crate::models::Page;
use crate::support::{backups, content_cache, heartbeat, sites, updates};

/// Asks for the newest CMS release; Admin → System shows the answer (src/support/updates.rs).
#[command("cms:check-updates")]
pub async fn check_updates(console: &mut Console) -> laravel::Result<()> {
    let status = updates::check().await?;
    match (&status.error, &status.latest) {
        (Some(error), _) => console.error(error),
        (None, Some(latest)) if status.available => console.info(format!(
            "Crustalis {} is out; this site runs {}. Bring it in with `npm run cms:update`.",
            latest.version, status.current
        )),
        _ => console.info(format!("Crustalis {} is the newest release.", status.current)),
    }

    Ok(())
}

/// Daily housekeeping: purge pages trashed over 30 days ago (on every site) and audit entries past
/// retention. Modules schedule their own pruning at the same time (`SCHEDULE_PRUNE`).
#[command("cms:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let pages = purge_every_site().await?;
    let logs = audit_logs::prune().await?;

    console.info(format!("Purged {pages} trashed page(s) and {logs} old audit entries."));

    Ok(())
}

/// Scheduled pages go live by themselves once their time comes; this refreshes what's cached for
/// visitors (the home page list, menus, the sitemap) when one did since the last run.
#[command("pages:publish-scheduled")]
pub async fn publish_scheduled(console: &mut Console) -> laravel::Result<()> {
    const CHECKED: &str = "pages:scheduled-checked-at";

    let now = laravel::now().timestamp();
    let since: Option<Timestamp> = cache::get(CHECKED).await?;

    let refreshed = publish_on_every_site(since).await?;
    if refreshed > 0 {
        console.info(format!(
            "Scheduled pages went live; the caches of {refreshed} site(s) were refreshed."
        ));
    }

    cache::put(CHECKED, now, 7.days()).await?;

    Ok(())
}

async fn purge_every_site() -> laravel::Result<u64> {
    let mut pages = 0;
    for site in sites::ids().await? {
        sites::enter(site);
        pages += trashed_pages::purge().await?;
    }
    sites::leave();

    Ok(pages)
}

/// Announces the pages that went live on each site since `since`, and refreshes the caches of the
/// sites that have any. Returns how many sites' caches were refreshed.
async fn publish_on_every_site(since: Option<Timestamp>) -> laravel::Result<usize> {
    let mut refreshed = 0;
    for site in sites::ids().await? {
        sites::enter(site);
        let went_live = match since {
            Some(since) => Page::went_live_since(since).await?,
            None => Vec::new(),
        };

        for page in &went_live {
            crate::emit!(crate::events::PageWentLive { page: page.clone() });
        }

        if since.is_none() || !went_live.is_empty() {
            content_cache::changed().await?;
            crate::emit!(crate::events::ContentChanged {});
            refreshed += 1;
        }
    }
    sites::leave();

    Ok(refreshed)
}

/// Back up the database (pg_dump on PostgreSQL, VACUUM INTO on SQLite) and keep the newest copies.
#[command("backup:run")]
pub async fn backup(console: &mut Console) -> laravel::Result<()> {
    let name = backups::run().await?;

    console.success(format!("Backup {name} created."));

    // The local backup stands, but a failed off-site copy fails the run, so the scheduler logs it.
    if backups::config().offsite().is_some() {
        match backups::offsite_status().await {
            Some(status) if status.name == name && status.ok => console.info("Copied off-site."),
            Some(status) if status.name == name => {
                return Err(laravel::Error::msg(format!(
                    "The off-site copy failed: {}",
                    status.error.unwrap_or_default()
                )));
            }
            _ => {}
        }
    }

    Ok(())
}

/// List the backups on the backup disk, newest first.
#[command("backup:list")]
pub async fn list(
    /// List the off-site copies (`BACKUP_OFFSITE_DISK`) instead.
    #[arg(long)]
    offsite: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let files = match offsite {
        true => backups::list_offsite().await?,
        false => backups::list().await?,
    };
    for backup in files {
        console.line(format!("{}  {} KB", backup.name, backup.size.div_ceil(1024)));
    }

    Ok(())
}

/// Replace the database with a backup. The database as it is now is saved as a new backup first,
/// so the restore can be undone. Stop the app and its workers first on SQLite.
#[command("backup:restore")]
pub async fn restore(
    /// The backup's file name, as `backup:list` shows it.
    name: String,
    /// Fetch it from the off-site disk (`BACKUP_OFFSITE_DISK`), as after losing this server.
    #[arg(long)]
    offsite: bool,
    /// Don't ask for confirmation.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let question = format!("Replace everything in the database with {name}?");
    if !force && !console.confirm(question).default(false).await? {
        console.info("Nothing was changed.");
        return Ok(1);
    }

    let saved = backups::restore(&name, offsite).await?;

    console.success(format!("Restored {name}. The database as it was is saved as {saved}."));
    console
        .info("If the backup is from an older version, run `migrate --force`; then restart the app and its workers.");

    Ok(0)
}

/// Print a new random key for `BACKUP_ENCRYPTION_KEY`. Keep a copy away from the server and the
/// bucket: without it, encrypted backups can't be restored.
#[command("backup:key")]
pub async fn key(console: &mut Console) -> laravel::Result<()> {
    console.line(backups::generate_key()?);

    Ok(())
}

/// Tell the uptime monitor at `HEARTBEAT_URL` the scheduler is running (scheduled every few minutes).
#[command("heartbeat:ping")]
pub async fn ping(console: &mut Console) -> laravel::Result<()> {
    match heartbeat::ping().await? {
        true => console.info("Heartbeat sent."),
        false => console.info("HEARTBEAT_URL isn't set; nothing to ping."),
    }

    Ok(())
}
