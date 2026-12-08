use laravel::config::filesystems::{Filesystems, S3Disk};
use laravel::config::{self, Env};

/// The framework's disks, plus `backups`: a second bucket on the same S3-compatible account
/// (`BACKUP_BUCKET`), for `BACKUP_DISK=backups`. Media is served straight from its bucket, so that
/// bucket is public; database dumps belong in one that isn't.
#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    if let Some(bucket) = env.get::<String>("BACKUP_BUCKET").filter(|bucket| !bucket.is_empty()) {
        let mut disk = S3Disk::from_env(env);
        disk.bucket = bucket;
        disk.public_url = None;
        filesystems.add_disk("backups", disk);
    }

    filesystems
}
