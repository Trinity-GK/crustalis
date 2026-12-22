//! Settings that work on one server but break once a second instance (or a restart) comes along.
//! Production logs a warning for each at startup, so a misconfigured deploy is obvious from the
//! first lines of its logs, on whatever platform it runs. Installed modules report their own
//! problems through `Module::checks`, logged in every environment and labelled with the module.

use laravel::config::Config;
use laravel::config::cache::{Cache, StoreConfig};
use laravel::config::filesystems::{DiskConfig, Filesystems};
use laravel::config::session::{Driver, Session};

use crate::config::cms::Cms;
use crate::modules::{self, Level, ModuleCheck};
use crate::support::backups::{self, BackupConfig};

pub async fn log(config: &Config) {
    for check in modules::checks(config) {
        let module = check.module;
        match check.level {
            Level::Note => tracing::info!(module, "Module {module}: {}", check.message),
            Level::Warning => tracing::warn!(module, "Module {module}: {}", check.message),
            Level::Error => tracing::error!(module, "Module {module}: {}", check.message),
        }
    }

    if let Some(error) = s3_unavailable(config) {
        tracing::error!("{error}");
    }

    if !config.app.env.is_production() {
        return;
    }

    for warning in warnings(config).into_iter().chain(offsite_warning().await) {
        tracing::warn!("{warning}");
    }
}

/// Whether the process keeps running (a server, worker or scheduler) rather than doing one command.
/// The scheduler starts a process for each command it runs, which would repeat the checks every minute.
pub fn stays_running(arguments: impl IntoIterator<Item = String>) -> bool {
    let command = arguments
        .into_iter()
        .skip(1)
        .find(|argument| !argument.starts_with('-'));

    command.is_none_or(|command| {
        matches!(
            command.as_str(),
            "serve" | "queue:work" | "schedule:work" | "reverb:start"
        )
    })
}

/// What the installed modules report, labelled with their names.
pub fn module_checks(config: &Config) -> Vec<ModuleCheck> {
    modules::checks(config)
}

/// When off-site backup is on and its last upload failed.
pub async fn offsite_warning() -> Option<String> {
    let config = laravel::config();
    let offsite = config.section::<BackupConfig>().offsite()?.to_owned();
    let status = backups::offsite_status().await.filter(|status| !status.ok)?;

    Some(format!(
        "The last off-site backup ({}, at {}) couldn't be uploaded to BACKUP_OFFSITE_DISK={offsite}: {}",
        status.name,
        status.at,
        status.error.unwrap_or_default()
    ))
}

/// A bucket in use by a binary built without the `s3` feature, which can't reach it: every upload
/// or backup would fail, so say so at startup instead.
pub fn s3_unavailable(config: &Config) -> Option<String> {
    if cfg!(feature = "s3") {
        return None;
    }

    let filesystems = config.section::<Filesystems>();
    let backups = config.section::<BackupConfig>();
    let cms = config.section::<Cms>();
    let in_use = [
        ("FILESYSTEM_DISK", Some(&filesystems.default)),
        ("MEDIA_DISK", Some(&cms.media_disk)),
        ("BACKUP_DISK", Some(&backups.disk)),
        ("BACKUP_OFFSITE_DISK", backups.offsite_disk.as_ref()),
    ];
    let buckets: Vec<String> = in_use
        .into_iter()
        .filter_map(|(setting, disk)| {
            let disk = disk?.trim();
            matches!(filesystems.disks.get(disk), Some(DiskConfig::S3(_))).then(|| format!("{setting}={disk}"))
        })
        .collect();
    if buckets.is_empty() {
        return None;
    }

    Some(format!(
        "{} is an S3 bucket, but this server was built without S3 support, so files can't be stored \
         there. Build it with `cargo build --release --features s3` (the Docker images already are).",
        buckets.join(", ")
    ))
}

pub fn warnings(config: &Config) -> Vec<String> {
    let mut warnings = Vec::new();

    let cache = config.section::<Cache>();
    if matches!(cache.stores.get(&cache.default), Some(StoreConfig::Memory) | None) {
        warnings.push(format!(
            "CACHE_STORE={} is private to this process: rate limits, scheduler locks and cached pages \
             aren't shared between instances. Use redis (or database).",
            cache.default
        ));
    }

    let session = config.section::<Session>();
    if matches!(session.driver, Driver::Memory | Driver::File) {
        warnings.push(
            "SESSION_DRIVER keeps sessions on this server only: visitors are signed out whenever \
             another instance answers or this one restarts. Use redis (or database)."
                .to_owned(),
        );
    }

    let cms = config.section::<Cms>();
    let backups = config.section::<BackupConfig>();
    let filesystems = config.section::<Filesystems>();
    for (setting, disk) in [("MEDIA_DISK", &cms.media_disk), ("BACKUP_DISK", &backups.disk)] {
        if matches!(filesystems.disks.get(disk), Some(DiskConfig::Local(_))) {
            warnings.push(format!(
                "{setting}={disk} is a directory on this server: every instance needs the same shared \
                 volume mounted there, or files go missing. Use an object store such as s3 when \
                 running more than one instance."
            ));
        }
    }

    let bucket = |disk: &str| match filesystems.disks.get(disk) {
        Some(DiskConfig::S3(s3)) => Some(s3.bucket.clone()),
        _ => None,
    };
    if let Some(shared) =
        bucket(&backups.disk).filter(|backup_bucket| bucket(&cms.media_disk).as_ref() == Some(backup_bucket))
    {
        warnings.push(format!(
            "BACKUP_DISK={} is the bucket media is served from ({shared}), which is public: anyone could \
             download a dump of the whole database. Set BACKUP_BUCKET to a private bucket and \
             BACKUP_DISK=backups.",
            backups.disk
        ));
    }

    if config.app.debug {
        warnings.push(
            "APP_DEBUG=true: error pages show stack traces and settings, and pages are sent without \
             their Content-Security-Policy (it's off so Vite's dev server works). Set APP_DEBUG=false."
                .to_owned(),
        );
    }

    warnings.extend(offsite_warnings(backups, filesystems, &bucket(&cms.media_disk)));

    warnings
}

/// Off-site backup that's switched on but can't work, or works less safely than it should.
fn offsite_warnings(backups: &BackupConfig, filesystems: &Filesystems, media_bucket: &Option<String>) -> Vec<String> {
    let mut warnings = Vec::new();

    if let Err(error) = backups.key() {
        warnings.push(format!("{error}: backups can't be made until it's fixed."));
    }

    let configured = backups
        .offsite_disk
        .as_deref()
        .map(str::trim)
        .filter(|disk| !disk.is_empty());
    let Some(disk) = configured else {
        return warnings;
    };

    if backups.offsite().is_none() {
        warnings.push(format!(
            "BACKUP_OFFSITE_DISK={disk} is the same disk as BACKUP_DISK, so there's no off-site copy."
        ));
        return warnings;
    }

    match filesystems.disks.get(disk) {
        None => warnings.push(format!(
            "BACKUP_OFFSITE_DISK={disk} isn't a configured disk: set BACKUP_S3_BUCKET (and BACKUP_S3_*)              for the `backups` disk."
        )),
        Some(DiskConfig::Local(_)) => warnings.push(format!(
            "BACKUP_OFFSITE_DISK={disk} is a directory on this server, not off-site storage."
        )),
        Some(DiskConfig::S3(s3)) if Some(&s3.bucket) == media_bucket.as_ref() => warnings.push(format!(
            "BACKUP_OFFSITE_DISK={disk} is the bucket media is served from ({}), which is public.",
            s3.bucket
        )),
        Some(_) => {}
    }

    if matches!(backups.key(), Ok(None)) {
        warnings.push(
            "Off-site backups aren't encrypted: set BACKUP_ENCRYPTION_KEY (`backup:key` makes one) so              the storage provider can't read the database."
                .to_owned(),
        );
    }

    warnings
}
