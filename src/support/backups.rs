//! Database backups: `pg_dump` (custom format) on PostgreSQL, `VACUUM INTO` on SQLite. Each dump is
//! written to a temporary file, then stored on `BACKUP_DISK` under `backups/`: the private `local`
//! disk by default (`storage/app/private/backups`), or an object store such as `s3` so that every
//! instance lists the same backups and none are lost with a server. The newest `BACKUP_KEEP` are kept.
//!
//! Off-site copies: with `BACKUP_OFFSITE_DISK` (usually `backups`, a bucket at another provider),
//! every backup is also uploaded there and pruned by the same rules; the last upload's outcome is
//! kept in the cache for Admin → System and the deployment checks. With `BACKUP_ENCRYPTION_KEY`,
//! dumps are encrypted (AES-256-GCM) before they leave the process, on every disk, and named
//! `*.enc`; `backup:restore` decrypts them. The key is separate from `APP_KEY` so that rotating
//! one doesn't lose the other, and it must be kept somewhere other than the server and the bucket.
//!
//! A dump is the whole database (password hashes, 2FA secrets, tokens), so: names end in a random
//! part nobody can guess, even on a bucket that turns out to be public; the scratch folder is
//! readable by this user only; and the database password never appears on a command line, where
//! other users could see it in the process list or an error message could carry it into the logs.

use aes_gcm::Aes256Gcm;
use aes_gcm::aead::{Aead, KeyInit, Nonce};
use base64::Engine;
use laravel::cache;
use laravel::config::Section;
use laravel::config::database::{Database, Source};
use laravel::db;
use laravel::process;
use laravel::storage::{self, Disk, FileResponse};
use laravel::stream::TryStreamExt;
use laravel::time::ToSpan;
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

const DIRECTORY: &str = "backups";
const ENCRYPTED: &str = ".enc";
/// Starts every encrypted backup, so a wrong file is told apart from a wrong key.
const MAGIC: &[u8] = b"CMSBACKUP1";
const OFFSITE_STATUS: &str = "backups:offsite:last";

#[derive(Debug, Clone, Section)]
pub struct BackupConfig {
    /// Where backups are stored: `local` (this server's private storage) or an object store like `s3`.
    #[env("BACKUP_DISK", default = "local")]
    pub disk: String,

    #[env("BACKUP_KEEP", default = 14)]
    pub keep: usize,

    /// Also delete backups older than this many days (`0`: keep them by count only).
    #[env("BACKUP_KEEP_DAYS", default = 0)]
    pub keep_days: u64,

    /// A second disk every backup is copied to, such as `backups` (see `config/filesystems.rs`).
    #[env("BACKUP_OFFSITE_DISK")]
    pub offsite_disk: Option<String>,

    /// 32 random bytes, base64-encoded (`backup:key` makes one). Backups are encrypted with it.
    #[env("BACKUP_ENCRYPTION_KEY")]
    pub encryption_key: Option<String>,
}

impl BackupConfig {
    /// The off-site disk, unless it's unset or the same as `BACKUP_DISK`.
    pub fn offsite(&self) -> Option<&str> {
        self.offsite_disk
            .as_deref()
            .map(str::trim)
            .filter(|disk| !disk.is_empty() && *disk != self.disk)
    }

    /// The encryption key, `None` when unset, and an error when it isn't 32 base64-encoded bytes.
    pub fn key(&self) -> laravel::Result<Option<[u8; 32]>> {
        let Some(key) = self
            .encryption_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty())
        else {
            return Ok(None);
        };
        let key = key.strip_prefix("base64:").unwrap_or(key);

        base64::engine::general_purpose::STANDARD
            .decode(key)
            .ok()
            .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
            .map(Some)
            .ok_or_else(|| {
                laravel::Error::msg("BACKUP_ENCRYPTION_KEY isn't 32 base64-encoded bytes (run `backup:key`)")
            })
    }
}

/// How the last upload to the off-site disk went.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OffsiteStatus {
    pub name: String,
    pub ok: bool,
    /// When it was tried, RFC 3339 in UTC.
    pub at: String,
    /// The first line of the error, when it failed.
    pub error: Option<String>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct BackupFile {
    pub name: String,
    pub size: u64,
}

pub async fn run() -> laravel::Result<String> {
    let stamp = stamp();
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

    save(&name, bytes).await
}

/// Stores a dump on the backup disk (encrypted, when there's a key) and prunes it, then copies it
/// off-site. Returns the stored name. A failed off-site copy is reported and recorded, but the
/// local backup stands: see [`offsite_status`].
pub async fn save(name: &str, bytes: Vec<u8>) -> laravel::Result<String> {
    let config = config();
    let (name, bytes) = match config.key()? {
        Some(key) => (format!("{name}{ENCRYPTED}"), encrypt(&key, &bytes)?),
        None => (name.to_owned(), bytes),
    };

    let primary = disk()?;
    primary.put(&format!("{DIRECTORY}/{name}"), bytes.clone()).await?;
    prune(&primary, &config).await?;

    if let Some(offsite) = config.offsite() {
        copy_offsite(offsite, &name, bytes, &config).await;
    }

    Ok(name)
}

async fn copy_offsite(offsite: &str, name: &str, bytes: Vec<u8>, config: &BackupConfig) {
    let uploaded: laravel::Result<()> = async {
        let disk = storage::disk(offsite)?;
        disk.put(&format!("{DIRECTORY}/{name}"), bytes).await?;
        prune(&disk, config).await
    }
    .await;

    let status = OffsiteStatus {
        name: name.to_owned(),
        ok: uploaded.is_ok(),
        at: laravel::now().timestamp().to_string(),
        error: uploaded.as_ref().err().map(|error| {
            let message = error.to_string();
            message.lines().next().unwrap_or_default().chars().take(300).collect()
        }),
    };

    if let Err(error) = uploaded {
        laravel::report(error.context(format!("the off-site copy of {name} to {offsite} failed")));
    }
    if let Err(error) = cache::put(OFFSITE_STATUS, &status, 365.days()).await {
        laravel::report(error);
    }
}

/// The last off-site upload, if any was tried.
pub async fn offsite_status() -> Option<OffsiteStatus> {
    cache::get(OFFSITE_STATUS).await.ok().flatten()
}

/// Every backup on the backup disk, newest first.
pub async fn list() -> laravel::Result<Vec<BackupFile>> {
    list_on(&disk()?).await
}

/// Every backup on the off-site disk, newest first.
pub async fn list_offsite() -> laravel::Result<Vec<BackupFile>> {
    list_on(&offsite_disk()?).await
}

async fn list_on(disk: &Disk) -> laravel::Result<Vec<BackupFile>> {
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

        postgres(
            url,
            &["pg_dump", "--format=custom", "--no-owner", "--file", file.as_str()],
        )?
        .run()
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

/// Replaces the database with the backup `name`, after saving the database as it is now as a new
/// backup (whose name is returned), so a restore can itself be undone.
///
/// PostgreSQL restores in one transaction with `psql`, all or nothing (see [`restore_script`]). SQLite swaps
/// the database file, so the app and its workers must be stopped first; a database with a live
/// write-ahead log is refused.
///
/// With `offsite`, the backup is fetched from `BACKUP_OFFSITE_DISK` instead, as after losing the
/// server. Encrypted backups (`*.enc`) are decrypted with `BACKUP_ENCRYPTION_KEY`.
pub async fn restore(name: &str, offsite: bool) -> laravel::Result<String> {
    let path = format!("{DIRECTORY}/{name}");
    let disk = match offsite {
        true => offsite_disk()?,
        false => disk()?,
    };
    if !is_backup_name(name) || !disk.exists(&path).await? {
        return Err(laravel::Error::msg(format!("There's no backup named {name}.")));
    }
    let encrypted = name.ends_with(ENCRYPTED);
    let plain = name.strip_suffix(ENCRYPTED).unwrap_or(name);

    let url = database_url()?;
    let postgres_url = url.starts_with("postgres");
    let expected = match postgres_url {
        true => ".dump",
        false => ".sqlite",
    };
    if !plain.ends_with(expected) {
        return Err(laravel::Error::msg(format!(
            "{name} is from another kind of database: this one restores {expected} backups."
        )));
    }

    let bytes = disk.get_with_limit(&path, MAX_RESTORE_BYTES).await?;
    let bytes = match encrypted {
        true => {
            let key = config().key()?.ok_or_else(|| {
                laravel::Error::msg(format!(
                    "{name} is encrypted: set BACKUP_ENCRYPTION_KEY to the key it was made with."
                ))
            })?;
            decrypt(&key, &bytes)?
        }
        false => bytes.to_vec(),
    };

    if !postgres_url {
        let target = sqlite_path(&url)?;
        let saved = save(&format!("backup-{}.sqlite", stamp()), sqlite_snapshot(&target).await?).await?;
        replace_sqlite(&target, &bytes).await?;

        return Ok(saved);
    }

    let saved = run().await?;

    let scratch = std::env::temp_dir().join(format!("cms-restore-{}", laravel::str::random(12)));
    private_dir(&scratch).await?;
    let file = scratch.join(plain);
    let script = scratch.join("restore.sql");
    let restored: laravel::Result<()> = async {
        tokio::fs::write(&file, &bytes).await?;
        process::Process::new(pg_restore_script(&file.to_string_lossy(), &script.to_string_lossy()))
            .timeout(30.minutes())
            .run()
            .await?
            .ensure_successful()?;
        let sql = restore_script(&tokio::fs::read_to_string(&script).await?);
        tokio::fs::write(&script, sql).await?;
        postgres(&url, &[&PSQL[..], &[script.to_string_lossy().as_ref()]].concat())?
            .run()
            .await?
            .ensure_successful()?;
        Ok(())
    }
    .await;
    let _ = tokio::fs::remove_dir_all(&scratch).await;
    restored?;

    Ok(saved)
}

/// Dumps bigger than this can't be restored from the backup disk in one piece.
const MAX_RESTORE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

fn stamp() -> String {
    format!(
        "{}-{}",
        laravel::now().strftime("%Y%m%d-%H%M%S"),
        laravel::str::random(16)
    )
}

/// A PostgreSQL client command (`pg_dump`, `psql`) for the database at `url`. The password
/// goes in `PGPASSWORD`, never on the command line.
fn postgres(url: &str, command: &[&str]) -> laravel::Result<process::Process> {
    let (arguments, password) = postgres_command(url, command)?;

    let mut process = process::Process::new(arguments).timeout(30.minutes());
    if let Some(password) = password {
        process = process.env("PGPASSWORD", password);
    }

    Ok(process)
}

/// The arguments and the password for [`postgres`].
fn postgres_command(url: &str, command: &[&str]) -> laravel::Result<(Vec<String>, Option<String>)> {
    let (url, password) = split_password(url)?;
    let mut arguments: Vec<String> = command.iter().map(|argument| (*argument).to_owned()).collect();
    arguments.extend(["--dbname".to_owned(), url]);

    Ok((arguments, password))
}

/// `pg_restore` turning the archive `file` into the SQL `script`, which replaces what's there.
fn pg_restore_script(file: &str, script: &str) -> Vec<String> {
    [
        "pg_restore",
        "--clean",
        "--if-exists",
        "--no-owner",
        "--file",
        script,
        file,
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Runs a script in one transaction, stopping at the first error, without the user's `.psqlrc`.
const PSQL: [&str; 6] = [
    "psql",
    "--no-psqlrc",
    "--quiet",
    "--set=ON_ERROR_STOP=1",
    "--single-transaction",
    "--file",
];

/// `pg_restore` 17 and later start their SQL with `SET transaction_timeout = 0;`, a setting servers
/// before 17 don't have, so the whole restore would fail there, and the image's client is newer than
/// many managed servers. The setting is made only where the server has it.
fn restore_script(sql: &str) -> String {
    sql.lines()
        .map(|line| match line {
            "SET transaction_timeout = 0;" => {
                "SELECT pg_catalog.set_config('transaction_timeout', '0', false) \
                 WHERE pg_catalog.current_setting('server_version_num')::int >= 170000;"
            }
            line => line,
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// The file a `sqlite:` URL points at.
fn sqlite_path(url: &str) -> laravel::Result<std::path::PathBuf> {
    let rest = url
        .strip_prefix("sqlite://")
        .or_else(|| url.strip_prefix("sqlite:"))
        .unwrap_or(url);
    let path = rest.split('?').next().unwrap_or_default();
    // `//./G:/app/db.sqlite`, the Windows device path the tests use.
    let path = path.strip_prefix("//./").unwrap_or(path);

    match path.is_empty() || path.contains(":memory:") {
        true => Err(laravel::Error::msg("an in-memory SQLite database can't be restored")),
        false => Ok(std::path::PathBuf::from(path)),
    }
}

fn sidecar(target: &std::path::Path, suffix: &str) -> std::path::PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(suffix);
    std::path::PathBuf::from(name)
}

/// The SQLite database's file as it is, refusing while something has it open for writing (its
/// write-ahead log has content): copying or replacing the file then would lose or corrupt data.
async fn sqlite_snapshot(target: &std::path::Path) -> laravel::Result<Vec<u8>> {
    let wal = tokio::fs::metadata(sidecar(target, "-wal")).await;
    if wal.is_ok_and(|wal| wal.len() > 0) {
        return Err(laravel::Error::msg(
            "the SQLite database is in use: stop the app, its queue workers and scheduler, then restore",
        ));
    }

    Ok(tokio::fs::read(target).await?)
}

/// Swaps in the backup in one step (write beside, then rename), then drops the old database's
/// write-ahead log and shared memory so SQLite doesn't replay them onto the restored file.
async fn replace_sqlite(target: &std::path::Path, bytes: &[u8]) -> laravel::Result<()> {
    let incoming = sidecar(target, ".restoring");
    tokio::fs::write(&incoming, bytes).await?;
    tokio::fs::rename(&incoming, target).await?;

    for suffix in ["-wal", "-shm"] {
        let _ = tokio::fs::remove_file(sidecar(target, suffix)).await;
    }

    Ok(())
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

/// A new random key for `BACKUP_ENCRYPTION_KEY`.
pub fn generate_key() -> laravel::Result<String> {
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(base64::engine::general_purpose::STANDARD.encode(key))
}

/// `MAGIC`, a random 96-bit nonce, then the AES-256-GCM ciphertext and tag.
pub fn encrypt(key: &[u8; 32], plain: &[u8]) -> laravel::Result<Vec<u8>> {
    let cipher = Aes256Gcm::new(key.into());
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce).map_err(|error| laravel::Error::msg(error.to_string()))?;

    let sealed = cipher
        .encrypt(&Nonce::<Aes256Gcm>::from(nonce), plain)
        .map_err(|_| laravel::Error::msg("the backup couldn't be encrypted"))?;

    Ok([MAGIC, &nonce, &sealed].concat())
}

pub fn decrypt(key: &[u8; 32], sealed: &[u8]) -> laravel::Result<Vec<u8>> {
    let rest = sealed
        .strip_prefix(MAGIC)
        .filter(|rest| rest.len() > 12)
        .ok_or_else(|| laravel::Error::msg("this isn't an encrypted backup"))?;
    let (nonce, sealed) = rest.split_at(12);
    let nonce = <[u8; 12]>::try_from(nonce).expect("split at 12");

    Aes256Gcm::new(key.into())
        .decrypt(&Nonce::<Aes256Gcm>::from(nonce), sealed)
        .map_err(|_| {
            laravel::Error::msg("the backup couldn't be decrypted: wrong BACKUP_ENCRYPTION_KEY, or the file is damaged")
        })
}

fn is_backup_name(name: &str) -> bool {
    let name = name.strip_suffix(ENCRYPTED).unwrap_or(name);

    name.starts_with("backup-")
        && (name.ends_with(".dump") || name.ends_with(".sqlite"))
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
}

async fn prune(disk: &Disk, config: &BackupConfig) -> laravel::Result<()> {
    let names: Vec<String> = list_on(disk).await?.into_iter().map(|file| file.name).collect();
    let cutoff = (config.keep_days > 0).then(|| {
        laravel::now()
            .timestamp()
            .saturating_sub((config.keep_days as i64 * 24).hours())
            .map(|cutoff| cutoff.strftime("%Y%m%d").to_string())
            .unwrap_or_default()
    });

    for name in expired(&names, config.keep, cutoff.as_deref()) {
        disk.delete(&format!("{DIRECTORY}/{name}")).await?;
    }

    Ok(())
}

/// Of `names` (newest first), those past the newest `keep`, or made before the `cutoff` day
/// (`YYYYMMDD`). The newest backup is always kept.
pub fn expired<'a>(names: &'a [String], keep: usize, cutoff: Option<&str>) -> Vec<&'a str> {
    names
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(index, name)| {
            let day = name.get(7..15).unwrap_or_default();
            *index >= keep.max(1) || cutoff.is_some_and(|cutoff| day < cutoff)
        })
        .map(|(_, name)| name.as_str())
        .collect()
}

pub fn config() -> BackupConfig {
    laravel::config().section::<BackupConfig>().clone()
}

fn disk() -> laravel::Result<Disk> {
    storage::disk(&config().disk)
}

fn offsite_disk() -> laravel::Result<Disk> {
    let config = config();
    let name = config
        .offsite()
        .ok_or_else(|| laravel::Error::msg("BACKUP_OFFSITE_DISK isn't set"))?;

    storage::disk(name)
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
    use super::{
        PSQL, decrypt, encrypt, expired, postgres_command, replace_sqlite, restore_script, sidecar, split_password,
        sqlite_path, sqlite_snapshot,
    };

    #[test]
    fn postgres_tools_get_the_password_from_the_environment() {
        let (arguments, password) = postgres_command("postgres://cms:secret@db/cms", &PSQL).unwrap();

        assert_eq!(arguments.last().map(String::as_str), Some("postgres://cms@db/cms"));
        assert!(arguments.iter().all(|argument| !argument.contains("secret")));
        assert!(arguments.contains(&"--single-transaction".to_owned()));
        assert_eq!(password.as_deref(), Some("secret"));
    }

    #[test]
    fn restores_set_transaction_timeout_only_on_servers_that_have_it() {
        let script = restore_script("SET statement_timeout = 0;\nSET transaction_timeout = 0;\nCREATE TABLE a ();");

        assert!(!script.contains("SET transaction_timeout"));
        assert!(script.contains("set_config('transaction_timeout', '0', false)"));
        assert!(script.contains("server_version_num')::int >= 170000"));
        assert!(script.starts_with("SET statement_timeout = 0;\n") && script.ends_with("CREATE TABLE a ();\n"));
    }

    #[test]
    fn sqlite_urls_point_at_their_file() {
        assert_eq!(
            sqlite_path("sqlite://storage/app/database.sqlite?mode=rwc").unwrap(),
            std::path::PathBuf::from("storage/app/database.sqlite")
        );
        assert_eq!(
            sqlite_path("sqlite:////./G:/app/test.sqlite?mode=rwc").unwrap(),
            std::path::PathBuf::from("G:/app/test.sqlite")
        );
        assert!(sqlite_path("sqlite::memory:").is_err());
    }

    #[tokio::test]
    async fn a_sqlite_restore_swaps_the_file_and_drops_the_old_log() {
        let dir = std::env::temp_dir().join(format!("cms-restore-test-{}", std::process::id()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let target = dir.join("db.sqlite");
        tokio::fs::write(&target, b"current").await.unwrap();
        tokio::fs::write(sidecar(&target, "-shm"), b"shm").await.unwrap();

        assert_eq!(sqlite_snapshot(&target).await.unwrap(), b"current");
        replace_sqlite(&target, b"from backup").await.unwrap();

        assert_eq!(tokio::fs::read(&target).await.unwrap(), b"from backup");
        assert!(!sidecar(&target, "-shm").exists());

        // A database something is writing to is left alone.
        tokio::fs::write(sidecar(&target, "-wal"), b"pending writes")
            .await
            .unwrap();
        assert!(sqlite_snapshot(&target).await.is_err());

        tokio::fs::remove_dir_all(&dir).await.unwrap();
    }

    #[test]
    fn the_password_is_taken_out_of_the_database_url() {
        let (url, password) = split_password("postgres://cms:p%40ss%3Aword@db:5432/cms?sslmode=require").unwrap();

        assert_eq!(url, "postgres://cms@db:5432/cms?sslmode=require");
        assert_eq!(password.as_deref(), Some("p@ss:word"));
        assert_eq!(split_password("postgres://db/cms").unwrap().1, None);
    }

    #[test]
    fn encrypted_backups_only_open_with_their_key() {
        let key = [7u8; 32];
        let sealed = encrypt(&key, b"the whole database").unwrap();

        assert!(!sealed.windows(8).any(|window| window == b"database"));
        assert_eq!(decrypt(&key, &sealed).unwrap(), b"the whole database");
        assert!(decrypt(&[8u8; 32], &sealed).is_err());
        assert!(decrypt(&key, b"backup-plain.sqlite").is_err());
        assert_ne!(
            sealed,
            encrypt(&key, b"the whole database").unwrap(),
            "nonces are random"
        );
    }

    #[test]
    fn retention_keeps_the_newest_by_count_and_age() {
        let names: Vec<String> = [
            "backup-20260310-x.dump",
            "backup-20260301-x.dump",
            "backup-20260201-x.dump",
        ]
        .map(String::from)
        .to_vec();

        assert_eq!(expired(&names, 2, None), ["backup-20260201-x.dump"]);
        assert_eq!(
            expired(&names, 14, Some("20260305")),
            ["backup-20260301-x.dump", "backup-20260201-x.dump"]
        );
        // However old, the newest one stays.
        assert_eq!(expired(&names, 14, Some("20990101")).len(), 2);
        assert!(expired(&names, 14, None).is_empty());
    }
}
