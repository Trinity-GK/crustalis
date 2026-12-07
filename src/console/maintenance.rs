use laravel::console::{Console, command};

use crate::http::handlers::admin::{audit_logs, trashed_pages};
use crate::support::backups;

/// Daily housekeeping: purge pages trashed over 30 days ago and audit entries past retention.
#[command("cms:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let pages = trashed_pages::purge().await?;
    let logs = audit_logs::prune().await?;

    console.info(format!("Purged {pages} trashed page(s) and {logs} old audit entries."));

    Ok(())
}

/// Back up the database (pg_dump on PostgreSQL, VACUUM INTO on SQLite) and keep the newest copies.
#[command("backup:run")]
pub async fn backup(console: &mut Console) -> laravel::Result<()> {
    let name = backups::run().await?;

    console.success(format!("Backup {name} created."));

    Ok(())
}
