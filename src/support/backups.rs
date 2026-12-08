//! Database backups: `pg_dump` (custom format) on PostgreSQL, `VACUUM INTO` on SQLite. Each dump is
//! written to a temporary file, then stored on `BACKUP_DISK` under `backups/`: the private `local`
//! disk by default (`storage/app/private/backups`), or an object store such as `s3` so that every
//! instance lists the same backups and none are lost with a server. The newest `BACKUP_KEEP` are kept.
//!
//! A dump is the whole database (password hashes, 2FA secrets, tokens), so: names end in a random
//! part nobody can guess, even on a bucket that turns out to be public; the scratch folder is
//! readable by this user only; and the database password never appears on a command line, where
//! other users could see it in the process list or an error message could carry it into the logs.

use laravel::config::Section;
use laravel::config::database::{Database, Source};
use laravel::db;
use laravel::process;
use laravel::storage::{self, Disk, FileResponse};
use laravel::stream::TryStreamExt;
use laravel::time::ToSpan;
use percent_encoding::percent_decode_str;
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
    let stamp = format!(
        "{}-{}",
        laravel::now().strftime("%Y%m%d-%H%M%S"),
        laravel::str::random(16)
    );
    let url = database_url()?;

    let scratch = std::env::temp_dir().join(format!("cms-backup-{}", laravel::str::random(12)));
    private_dir(&scratch).await?;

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

        let (url, password) = split_password(url)?;
        let mut pg_dump = process::Process::new([
            "pg_dump",
            "--format=custom",
            "--no-owner",
            "--file",
            file.as_str(),
            url.as_str(),
        ])
        .timeout(30.minutes());
        if let Some(password) = password {
            pg_dump = pg_dump.env("PGPASSWORD", password);
        }

        pg_dump.run().await?.ensure_successful()?;

        Ok((name, path))
    } else {
        let name = format!("backup-{stamp}.sqlite");
        let path = scratch.join(&name);
        let file = path.to_string_lossy().to_string();

        db::query!("VACUUM INTO {file}").statement().await?;

        Ok((name, path))
    }
}

/// Creates `path` so that only this user can read what goes in it.
async fn private_dir(path: &std::path::Path) -> laravel::Result<()> {
    let mut builder = tokio::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);

    Ok(builder.create(path).await?)
}

/// The database URL without its password, and the password (for `PGPASSWORD`).
fn split_password(url: &str) -> laravel::Result<(String, Option<String>)> {
    let mut parsed = url::Url::parse(url).map_err(|_| laravel::Error::msg("DATABASE_URL isn't a valid URL"))?;
    let password = parsed
        .password()
        .map(|password| percent_decode_str(password).decode_utf8_lossy().into_owned());
    let _ = parsed.set_password(None);

    Ok((parsed.to_string(), password))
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

#[cfg(test)]
mod tests {
    use super::split_password;

    #[test]
    fn the_password_is_taken_out_of_the_database_url() {
        let (url, password) = split_password("postgres://cms:p%40ss%3Aword@db:5432/cms?sslmode=require").unwrap();

        assert_eq!(url, "postgres://cms@db:5432/cms?sslmode=require");
        assert_eq!(password.as_deref(), Some("p@ss:word"));
        assert_eq!(split_password("postgres://db/cms").unwrap().1, None);
    }
}
