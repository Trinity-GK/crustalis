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
use crate::support::backups::BackupConfig;
use crate::support::image_providers::{self, ImageConfig};

pub fn log(config: &Config) {
    for check in modules::checks(config) {
        match check.level {
            Level::Note => tracing::info!(module = check.module, "{}", check.message),
            Level::Warning => tracing::warn!(module = check.module, "{}", check.message),
            Level::Error => tracing::error!(module = check.module, "{}", check.message),
        }
    }

    if !config.app.env.is_production() {
        return;
    }

    for warning in warnings(config) {
        tracing::warn!("{warning}");
    }
}

/// What the installed modules report, labelled with their names.
pub fn module_checks(config: &Config) -> Vec<ModuleCheck> {
    modules::checks(config)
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

    warnings.extend(image_providers::warning(config.section::<ImageConfig>()));

    warnings
}
