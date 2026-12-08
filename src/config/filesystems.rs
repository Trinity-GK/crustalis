use laravel::config::filesystems::{Filesystems, S3Disk};
use laravel::config::{self, Env};

/// The framework's disks, plus `backups`: a private bucket for database dumps, for
/// `BACKUP_DISK=backups` or `BACKUP_OFFSITE_DISK=backups`. Media is served straight from its bucket,
/// so that bucket is public; dumps belong in one that isn't.
///
/// The bucket is `BACKUP_S3_BUCKET` (or the older `BACKUP_BUCKET`). It uses the media bucket's
/// `AWS_*` account unless `BACKUP_S3_*` names another one, so backups can live with a different
/// provider (R2, B2, MinIO...) than media, as an off-site copy should.
#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    let setting = |name: &str| env.get::<String>(name).filter(|value| !value.trim().is_empty());

    if let Some(bucket) = setting("BACKUP_S3_BUCKET").or_else(|| setting("BACKUP_BUCKET")) {
        let mut disk = S3Disk::from_env(env);
        disk.bucket = bucket;
        disk.public_url = None;

        if let Some(region) = setting("BACKUP_S3_REGION") {
            disk.region = region;
        }
        if let Some(endpoint) = setting("BACKUP_S3_ENDPOINT") {
            disk.endpoint = Some(endpoint);
        }
        if env.get::<bool>("BACKUP_S3_PATH_STYLE").unwrap_or(false) {
            disk.path_style = true;
        }
        if let (Some(key), Some(secret)) = (setting("BACKUP_S3_KEY"), setting("BACKUP_S3_SECRET")) {
            disk = disk.credentials(key, secret);
        }

        filesystems.add_disk("backups", disk);
    }

    filesystems
}
