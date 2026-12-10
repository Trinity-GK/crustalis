# Backups

The CMS backs up its database every night and keeps the newest copies. It can also copy each backup to a private bucket somewhere else, encrypted, so losing the server doesn't lose the data. Staff with the right permission start and download backups in the admin; restoring is a command.

## In the admin

**Admin → System**, for roles with `system.manage`:

1. Under **Backups**, press **Back up now** to make one. The list shows the newest first, with "Daily at 03:30, plus any you start here."
2. Press **Download** next to one to save it. Downloads and new backups need your password confirmed ([Sudo mode](sudo-mode.md)).
3. The card says whether backups are **Encrypted before upload.** or **Not encrypted: set BACKUP_ENCRYPTION_KEY.**, and shows the last off-site copy, or that it failed.

Making and downloading backups is recorded in the [audit log](audit-log.md).

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `SCHEDULE_BACKUP` | `30 3 * * *` | When `backup:run` runs (cron, UTC, or `off`) |
| `BACKUP_DISK` | `local` | Where backups go, under `backups/`. `local` is `storage/app/private/backups` |
| `BACKUP_KEEP` | `14` | How many to keep on each disk |
| `BACKUP_KEEP_DAYS` | `0` | Also delete backups older than this many days (0: by count only). The newest is always kept |
| `BACKUP_OFFSITE_DISK` | | A second disk every backup is copied to, usually `backups` |
| `BACKUP_S3_BUCKET`, `BACKUP_S3_REGION`, `BACKUP_S3_ENDPOINT`, `BACKUP_S3_KEY`, `BACKUP_S3_SECRET`, `BACKUP_S3_PATH_STYLE` | | The private `backups` disk. Settings left out come from the media bucket's `AWS_*` |
| `BACKUP_ENCRYPTION_KEY` | | Encrypt every backup (AES-256-GCM) before it's stored anywhere |

## For developers

```sh
cargo run -- backup:run                            # make one now (pg_dump on Postgres, VACUUM INTO on SQLite)
cargo run -- backup:list                           # newest first, with sizes
cargo run -- backup:list --offsite                 # the off-site copies
cargo run -- backup:restore <name>                 # asks first; --force doesn't
cargo run -- backup:restore <name> --offsite       # fetch it from the off-site disk
cargo run -- backup:key                            # print a new BACKUP_ENCRYPTION_KEY
```

**Off-site and encrypted**, for example on Cloudflare R2:

```ini
BACKUP_OFFSITE_DISK=backups
BACKUP_S3_BUCKET=acme-cms-backups
BACKUP_S3_REGION=auto
BACKUP_S3_ENDPOINT=https://<account>.r2.cloudflarestorage.com
BACKUP_S3_KEY=...
BACKUP_S3_SECRET=...
BACKUP_ENCRYPTION_KEY=...   # from `cargo run -- backup:key`
```

Encrypted backups end in `.enc`. Keep a copy of the key in a password manager or secrets vault, away from the server and the bucket: without it they can't be restored. A failed off-site upload keeps the local backup but makes `backup:run` exit with an error, so the scheduler logs it.

**Restoring.** `backup:restore` first saves the database as it is now as a new backup, so a restore can be undone. On Postgres it restores in one transaction. On SQLite, stop the app, its workers and the scheduler first; a database in use is refused. Afterwards:

```sh
cargo run -- migrate --force   # if the backup is from an older version
```

then restart the app and its workers. On a fresh server after losing the old one, set the same `BACKUP_S3_*` and `BACKUP_ENCRYPTION_KEY`, then restore with `--offsite`.

## Limits and gotchas

- A dump holds everything, including password hashes, 2FA secrets and tokens. Never put backups in the public media bucket: the startup checks warn when `BACKUP_DISK` or `BACKUP_OFFSITE_DISK` is that bucket.
- `BACKUP_DISK=local` on more than one instance, or on a server you might lose, is a startup warning in production.
- Postgres backups need `pg_dump` matching the server's major version. The Docker image has it; `cargo run -- doctor` checks it.
- A restore only takes a backup of the same kind of database.
- Practise a restore now and then, on a spare database.

## See also

- [Operations: off-site backups](../operations.md#off-site-backups), [Deployment: backups](../deployment.md#backups), [Deployment checks](deployment-checks.md), the SYS rules in [Business rules](../business-rules.md#operations)
- [src/console/maintenance.rs](../../src/console/maintenance.rs), [src/support/backups.rs](../../src/support/backups.rs)
