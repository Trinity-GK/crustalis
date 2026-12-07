//! Database backups: `pg_dump` (custom format) on PostgreSQL, `VACUUM INTO` on SQLite. Files go to
//! `storage/app/private/backups` (the private `local` disk, never served) and, when `BACKUP_DISK`
//! names another disk such as `s3`, are copied there too. The newest `BACKUP_KEEP` files are kept.

use std::path::PathBuf;

use laravel::config::Section;
use laravel::config::database::{Database, Source};
use laravel::db;
use laravel::process;
use laravel::storage;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Section)]
pub struct BackupConfig {
    /// A second disk (like `s3`) to copy each backup to, off the server.
    #[env("BACKUP_DISK")]
    pub disk: Option<String>,

    #[env("BACKUP_KEEP", default = 14)]
    pub keep: usize,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct BackupFile {
    pub name: String,
    pub size: u64,
}

pub async fn run() -> laravel::Result<String> {
    let stamp = laravel::now().strftime("%Y%m%d-%H%M%S").to_string();
    let url = database_url()?;
    let directory = directory();

    tokio::fs::create_dir_all(&directory).await?;

    let name = if url.starts_with("postgres") {
        let name = format!("backup-{stamp}.dump");
        let path = directory.join(&name).to_string_lossy().to_string();

        process::run([
            "pg_dump",
            "--format=custom",
            "--no-owner",
            "--file",
            path.as_str(),
            url.as_str(),
        ])
        .await?
        .ensure_successful()?;

        name
    } else {
        let name = format!("backup-{stamp}.sqlite");
        let path = directory.join(&name).to_string_lossy().to_string();

        db::query!("VACUUM INTO {path}").statement().await?;

        name
    };

    let config = laravel::config().section::<BackupConfig>().clone();

    if let Some(disk) = config
        .disk
        .as_deref()
        .filter(|disk| !disk.is_empty() && *disk != "local")
    {
        let bytes = tokio::fs::read(directory.join(&name)).await?;
        storage::disk(disk)?.put(&format!("backups/{name}"), bytes).await?;
    }

    prune(config.keep.max(1)).await?;

    Ok(name)
}

pub async fn list() -> laravel::Result<Vec<BackupFile>> {
    let mut files = Vec::new();

    let Ok(mut entries) = tokio::fs::read_dir(directory()).await else {
        return Ok(files);
    };

    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().to_string();

        if is_backup_name(&name) {
            files.push(BackupFile {
                size: entry.metadata().await?.len(),
                name,
            });
        }
    }

    files.sort_by(|a, b| b.name.cmp(&a.name));

    Ok(files)
}

/// The on-disk path of a backup, only for names that look like ours (no traversal).
pub fn path_of(name: &str) -> Option<PathBuf> {
    is_backup_name(name).then(|| directory().join(name))
}

fn is_backup_name(name: &str) -> bool {
    name.starts_with("backup-")
        && (name.ends_with(".dump") || name.ends_with(".sqlite"))
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
}

fn directory() -> PathBuf {
    laravel::config().app.base_path.join("storage/app/private/backups")
}

async fn prune(keep: usize) -> laravel::Result<()> {
    for file in list().await?.into_iter().skip(keep) {
        tokio::fs::remove_file(directory().join(file.name)).await?;
    }

    Ok(())
}

fn database_url() -> laravel::Result<String> {
    let config = laravel::config();
    let database = config.section::<Database>();

    let Some(connection) = database.connections.get(&database.default) else {
        return Err(laravel::Error::msg("the default database connection isn't configured"));
    };

    match &connection.source {
        Source::Url(url) => Ok(url.clone()),
        _ => Err(laravel::Error::msg(
            "backups need the database configured by URL (DATABASE_URL)",
        )),
    }
}
