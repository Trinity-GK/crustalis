use laravel::cache;
use laravel::console::{Console, command};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::http::handlers::admin::{audit_logs, trashed_pages};
use crate::models::Page;
use crate::support::{backups, content_cache, webhooks};

/// Daily housekeeping: purge pages trashed over 30 days ago and audit entries past retention.
#[command("cms:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let pages = trashed_pages::purge().await?;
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

    let went_live = match since {
        Some(since) => Page::went_live_since(since).await?,
        None => Vec::new(),
    };

    for page in &went_live {
        webhooks::page_changed("page.went_live", page).await;
    }

    if since.is_none() || !went_live.is_empty() {
        content_cache::changed().await?;
        crate::emit!(crate::events::ContentChanged {});
        console.info("Scheduled pages went live; the site's caches were refreshed.");
    }

    cache::put(CHECKED, now, 7.days()).await?;

    Ok(())
}

/// Back up the database (pg_dump on PostgreSQL, VACUUM INTO on SQLite) and keep the newest copies.
#[command("backup:run")]
pub async fn backup(console: &mut Console) -> laravel::Result<()> {
    let name = backups::run().await?;

    console.success(format!("Backup {name} created."));

    Ok(())
}

/// List the backups on the backup disk, newest first.
#[command("backup:list")]
pub async fn list(console: &mut Console) -> laravel::Result<()> {
    for backup in backups::list().await? {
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

    let saved = backups::restore(&name).await?;

    console.success(format!("Restored {name}. The database as it was is saved as {saved}."));
    console
        .info("If the backup is from an older version, run `migrate --force`; then restart the app and its workers.");

    Ok(0)
}
