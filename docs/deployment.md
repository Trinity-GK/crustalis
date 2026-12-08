# Deployment

One image (or one binary plus `public/`), configured by environment variables. It runs the same on Docker Compose, Kubernetes, Railway, Render, Fly.io, Cloud Run, Heroku-style platforms or a VM with systemd.

## Docker Compose

```sh
cp docker/compose.env.example docker/compose.env   # set APP_KEY, DB_PASSWORD, REDIS_PASSWORD, REVERB_APP_*
docker compose --env-file docker/compose.env up --build
docker compose --env-file docker/compose.env run --rm -it admin user:create-admin
```

Site at http://localhost:8000, admin at http://admin.localhost:8001/admin. Services: `db`, `redis`, `migrate` (one-off), `site`, `admin`, `worker`, `scheduler`, `ssr`, `reverb`, and optional `pgbouncer` (profile). It uses the same ports as `npm run dev`, so run one or the other.

## On any platform

| Service | Command / role |
| --- | --- |
| Release step | `migrate --force` (directly against Postgres, never through PgBouncer) |
| Site | `APP_ROLE=site`, plus the SSR container (`node bootstrap/ssr/ssr.js`) and `SSR_URL` |
| Admin | `APP_ROLE=admin` |
| Worker | `queue:work` |
| Scheduler | `schedule:work`, or `schedule:run` every minute from cron / a Kubernetes CronJob / the platform's cron |
| WebSockets | `reverb:start`, or a managed Pusher-protocol service |

The app listens on `PORT` when the platform sets it. Health checks: `/up` for load balancers, `/health` with `HEALTH_TOKEN` for database, cache, queue and storage.

## Scaling out

| Concern | What to do |
| --- | --- |
| Cache, sessions, queue | Redis (the Compose default) or the database; never `memory` or file sessions |
| Database connections | Keep instances × `DB_MAX_CONNECTIONS` under Postgres' limit; beyond that, PgBouncer in transaction mode with `max_prepared_statements` > 0 |
| Uploads and backups | `MEDIA_DISK=s3` and `BACKUP_DISK=backups` with a private `BACKUP_BUCKET` (never the public media bucket), or one shared volume |
| CDN | `MEDIA_URL` and `ASSET_URL`; hashed assets and media are sent as `immutable`, everything else as `private, no-cache` |
| Scheduler | Safe on many runners: each task takes a cache lock and never overlaps |
| WebSockets | A managed or clustered Pusher-protocol server |

In production the app logs a warning at startup for each single-server setting (in-memory cache, file sessions, local media or backup disk), and when backups would land in the public media bucket.

## Backups

`backup:run` (scheduled) dumps Postgres with `pg_dump` or SQLite with `VACUUM INTO`, stores it on `BACKUP_DISK` under `backups/`, and keeps the newest `BACKUP_KEEP`. A dump holds everything (password hashes, 2FA secrets, tokens), so names end in a random part, the scratch folder is private to the app's user, and the database password reaches `pg_dump` through `PGPASSWORD`, never the command line. Admins with `system.manage` create and download backups at `/admin/system`. `backup:list` shows them; `backup:restore <name>` puts one back, after saving the database as it is now as a new backup, so a restore can be undone. Postgres restores in a single transaction (all or nothing); on SQLite, stop the app, its workers and the scheduler first (a database in use is refused). Afterwards run `migrate --force` if the backup is from an older version, and restart. Practise a restore now and then: a backup you've never restored isn't one yet.

## Production checklist

- `APP_ENV=production`, `APP_DEBUG=false`, a unique `APP_KEY`
- HTTPS `APP_URL` per service, separate `SESSION_COOKIE` names
- `npm run build:ssr`, then the release binary or the Docker image
- A queue worker and a scheduler running
- A real `MAIL_MAILER`
- `TRUSTED_PROXIES` behind a load balancer: its addresses, not `*`
- App ports reachable only through your proxy (Compose publishes them on `127.0.0.1`)
- `HEALTH_TOKEN` for monitoring
- `BACKUP_DISK` off the server, in a private bucket
- `EXAMPLES_ENABLED` unset
- No startup warnings in the logs
