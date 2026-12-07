//! Database backups: `pg_dump` (custom format) on PostgreSQL, `VACUUM INTO` on SQLite. Each dump is
//! written to a temporary file, then stored on `BACKUP_DISK` under `backups/`: the private `local`
//! disk by default (`storage/app/private/backups`), or an object store such as `s3` so that every
//! instance lists the same backups and none are lost with a server. The newest `BACKUP_KEEP` are kept.

use laravel::config::Section;
use laravel::config::database::{Database, Source};
use laravel::db;
use laravel::process;
use laravel::storage::{self, Disk, FileResponse};
use laravel::stream::TryStreamExt;
use serde::Serialize;
use ts_rs::TS;

const DIRECTORY: &str = "backups";

#[derive(Debug, Clone, Section)]
pub struct BackupConfig {
    /// Where backups are stored: `local` (this server's private storage) or an object store like `s3`.
    #[env("BACKUP_DISK", default = "local")]
    pub disk: String,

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

    let scratch = std::env::temp_dir().join(format!("cms-backup-{}", laravel::str::random(12)));
    tokio::fs::create_dir_all(&scratch).await?;

    let dumped = match dump(&url, &stamp, &scratch).await {
        // The whole dump is read into memory, which is fine for a CMS database; stream it instead
        // if dumps grow to gigabytes.
        Ok((name, path)) => tokio::fs::read(&path)
            .await
            .map(|bytes| (name, bytes))
            .map_err(Into::into),
        Err(error) => Err(error),
    };

    let _ = tokio::fs::remove_dir_all(&scratch).await;
    let (name, bytes) = dumped?;

    save(&name, bytes).await?;

    Ok(name)
}

/// Stores a dump on the backup disk, then drops all but the newest `BACKUP_KEEP`.
pub async fn save(name: &str, bytes: Vec<u8>) -> laravel::Result<()> {
    disk()?.put(&format!("{DIRECTORY}/{name}"), bytes).await?;

    prune(config().keep.max(1)).await
}

/// Every backup on the backup disk, newest first.
pub async fn list() -> laravel::Result<Vec<BackupFile>> {
    let disk = disk()?;

    let paths: Vec<String> = match disk.files(DIRECTORY).try_collect().await {
        Ok(paths) => paths,
        // No backups yet: a local disk has no directory until the first one.
        Err(_) => return Ok(Vec::new()),
    };

    let mut files = Vec::new();
    for path in paths {
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        if is_backup_name(&name) {
            files.push(BackupFile {
                size: disk.size(&path).await?,
                name,
            });
        }
    }

    files.sort_by(|a, b| b.name.cmp(&a.name));

    Ok(files)
}

/// A download of one backup, only for names that look like ours (no traversal).
pub fn download(name: &str) -> Option<laravel::Result<FileResponse>> {
    is_backup_name(name).then(|| disk().and_then(|disk| disk.download(&format!("{DIRECTORY}/{name}"))))
}

async fn dump(url: &str, stamp: &str, scratch: &std::path::Path) -> laravel::Result<(String, std::path::PathBuf)> {
    if url.starts_with("postgres") {
        let name = format!("backup-{stamp}.dump");
        let path = scratch.join(&name);
        let file = path.to_string_lossy().to_string();

        process::run(["pg_dump", "--format=custom", "--no-owner", "--file", file.as_str(), url])
            .await?
            .ensure_successful()?;

        Ok((name, path))
    } else {
        let name = format!("backup-{stamp}.sqlite");
        let path = scratch.join(&name);
        let file = path.to_string_lossy().to_string();

        db::query!("VACUUM INTO {file}").statement().await?;

        Ok((name, path))
    }
}

fn is_backup_name(name: &str) -> bool {
    name.starts_with("backup-")
        && (name.ends_with(".dump") || name.ends_with(".sqlite"))
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
}

async fn prune(keep: usize) -> laravel::Result<()> {
    let disk = disk()?;

    for file in list().await?.into_iter().skip(keep) {
        disk.delete(&format!("{DIRECTORY}/{}", file.name)).await?;
    }

    Ok(())
}

fn config() -> BackupConfig {
    laravel::config().section::<BackupConfig>().clone()
}

fn disk() -> laravel::Result<Disk> {
    storage::disk(&config().disk)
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
