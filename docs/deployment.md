# Deployment

One image (or one binary plus `public/`), configured by environment variables. It runs the same on Docker Compose, Kubernetes, Railway, Render, Fly.io, Cloud Run, Heroku-style platforms or a VM with systemd. A second, small image (`docker/ssr.Dockerfile`) renders the public site's first HTML.

Commands are whole: `app migrate --force`, `app queue:work`. The image has no entrypoint, so a platform's start command means the same thing everywhere.

## Choosing a host

`deploy/` has a ready setup for each of these. Rename the services and URLs in it, add your secrets, and deploy.

| Host | Setup | Good for | You provide |
| --- | --- | --- | --- |
| Any server with Docker (AWS EC2 or Lightsail, Hetzner, DigitalOcean, a box at home) | [`deploy/vm/`](#one-server-with-https) | The cheapest and simplest: everything on one machine, HTTPS from Caddy | Three DNS names, off-site backups |
| [Railway](#railway) | `npm run railway` | One command sets up everything, buckets and secrets included; pushing to GitHub deploys | A GitHub repository, DNS names if you want your own |
| [Render](#render) | `deploy/render/render.yaml` | The same, as a Blueprint | Two buckets |
| [Fly.io](#flyio) | `deploy/fly/*.toml` | Machines near your visitors | Postgres, Redis, two buckets |
| [AWS, managed](#aws-with-ecs) | ECS Fargate, RDS, ElastiCache, S3 | Large sites, an AWS-only company | An AWS account set up for it |

Vercel, Netlify and Cloudflare Pages don't fit. They run functions that stop after each request. The CMS is a long-running server with a queue worker, a scheduler and a WebSocket server. Put Cloudflare or another CDN in front of any host above instead (`ASSET_URL`, `MEDIA_URL`).

Every platform needs the same pieces:

- **Postgres** and **Redis** (or Valkey).
- **Two buckets** once more than one machine runs the app: a public one for media and a private one for backups (S3, R2, B2, Tigris, Spaces...). A single server can use its own disk. The Docker images can reach buckets; a server built with cargo instead needs `cargo build --release --features s3` ([Configuration → Storage](configuration.md#storage-and-cdn)).
- **The services:** site, admin, SSR, worker, scheduler and WebSockets, with `app migrate --force` before each release.
- **Secrets:** `APP_KEY` (`cargo run -- key:generate --show`) and `REVERB_APP_ID`, `REVERB_APP_KEY`, `REVERB_APP_SECRET` (any random strings).
- **A first admin**, once: `app user:create-admin` in a shell on the admin service.

### One server with HTTPS

1. Point three DNS names at the server, for example `example.com`, `admin.example.com` and `ws.example.com`.
2. Open ports 80 and 443, and install Docker.
3. Copy `docker/compose.env.example` to `docker/compose.env` and fill it in. Add `SITE_DOMAIN`, `ADMIN_DOMAIN` and `WS_DOMAIN`.
4. Start everything, with Caddy in front:

```sh
docker compose -f compose.yaml -f deploy/vm/compose.https.yaml --env-file docker/compose.env up -d --build
docker compose -f compose.yaml -f deploy/vm/compose.https.yaml --env-file docker/compose.env run --rm -it admin app user:create-admin
```

Caddy gets and renews the certificates. The overlay derives the app's URLs from the three names and trusts only Caddy as a proxy. It also stops publishing the app's own ports. Send backups off the server: `BACKUP_DISK=backups` with a private `BACKUP_BUCKET`. On AWS, a Lightsail instance or an EC2 `t4g.small` or larger with 2 GB of memory is enough for a small site. Build the image elsewhere (CI, or `docker buildx` for `linux/arm64`) if the server is small: compiling the Rust server needs several GB of memory.

### Railway

One command puts the CMS on Railway, and brings it up to date after you change anything:

```sh
railway login
npm run railway -- --site-domain example.com --admin-domain admin.example.com --media-domain media.example.com
```

It needs the [Railway CLI](https://docs.railway.com/cli) 5.42.1 or newer. Leave the domains out to use Railway's own `*.up.railway.app` addresses. Here is what it does:

1. Links this folder to a Railway project, creating one (`--name`, default `crustalis`) the first time.
2. Creates two private buckets, `<name>-media` and `<name>-backups` (`--region`: `sin`, `sjc`, `iad` or `ams`; default `sin`), and reads their keys.
3. Keeps the secrets the admin service already has and generates the missing ones: `APP_KEY`, `BACKUP_ENCRYPTION_KEY`, `HEALTH_TOKEN` and, for the full preset, the Reverb keys. The first time, it prints `BACKUP_ENCRYPTION_KEY`: keep a copy away from Railway, or backups can't be restored.
4. Applies [`deploy/railway/railway.ts`](../deploy/railway/railway.ts) with those filled in. It works from a copy that it deletes afterwards, so no secret lands in the repository. Railway compares the file with the live project and changes only what differs.
5. Gives each service without a custom domain a Railway address, and prints the DNS records for your own domains: a CNAME and a `_railway-verify` TXT record for each. On Cloudflare, keep the CNAMEs DNS-only (grey cloud) until Railway has issued the certificates.

`--plan` shows what would change without changing anything. `--yes` skips Railway's confirmation. `--repository owner/name` and `--branch` pick what Railway builds; they default to `origin` and the current branch.

**The lean preset** (the default) suits most sites. It runs site, admin and the SSR renderer from GitHub, plus Postgres, the two buckets and `media`. That's a small Bun function that serves the media bucket, because Railway buckets are private ([`deploy/railway/media-proxy.ts`](../deploy/railway/media-proxy.ts)). Jobs run inside the request that queues them (`QUEUE_CONNECTION=sync`), sessions and the cache live in Postgres, and there are no live updates. **`--preset full`** adds Redis, a queue worker and the WebSocket server (Reverb) for live updates.

Things to know:

- **GitHub access.** Railway builds from GitHub, so its GitHub app needs access to the repository. If a build says Railway can't see it, install the app at <https://github.com/apps/railway-app/installations/new>, then redeploy. If you can't do that yet, deploy an export of the branch by hand: `git archive --format=tar.gz -o /tmp/site.tgz HEAD`, unpack it in an empty folder, link it, and run `railway up --service <name>` for each service.
- **Your own settings.** The file owns the variables it declares: a later run sets them back. Set mail (`MAIL_*`), error reporting (`SENTRY_*`), `HEARTBEAT_URL`, Turnstile, `APP_NAME` and `APP_LOCALES` on the services in the dashboard: the command leaves those alone.
- **The Dockerfiles.** Railway refuses BuildKit cache mounts, so it builds `docker/railway/app.Dockerfile` and `docker/railway/ssr.Dockerfile`. They're the repository's Dockerfiles without the mounts, and with the app's log as JSON (see **Logs**). `npm run railway:dockerfiles` writes them, and CI fails when they're out of date when a Dockerfile copies a file that isn't in the repository, or when the server stage doesn't copy a file the Rust code compiles in (CI builds no image, so these would otherwise only fail on the server).
- **Scheduled tasks** run inside the admin service (`SCHEDULE_IN_SERVER=true` in its Dockerfile): Railway bills memory by the minute, and a scheduler of its own takes as much as another server while it waits. If you set the project up before this, delete its `scheduler` service after the admin has deployed (`npm run railway` does it too); until then nothing runs twice. Don't let the admin service sleep (Railway's serverless setting), or its tasks wait too.
- **Logs.** Railway marks plain text on stderr as an error, whatever level it says, so its Dockerfile sets `LOG_FORMAT=json`: each line then shows with its own level. Set it yourself on a service that runs a prebuilt image. Keep `LOG_CHANNEL=stderr`: the scheduler discards what its commands write to stdout, so their errors would be lost. With `SCHEDULE_IN_SERVER`, what those commands print ("Backup … created.") is logged as `info`.
- **Buckets** are path-style with region `auto` (`AWS_USE_PATH_STYLE_ENDPOINT=true`, `BACKUP_S3_PATH_STYLE=true`), and `TRUSTED_PROXIES=100.64.0.0/10` trusts Railway's edge. Both are set for you.
- **The first admin:** `railway ssh --service admin -- app user:create-admin`.

### Render

New → Blueprint, pick the repository, and set the Blueprint path to `deploy/render/render.yaml`. Render creates Postgres, Key Value, and the site, admin, SSR, worker, scheduler and WebSocket services. It asks for the `sync: false` values (`APP_KEY`, the URLs, mail, buckets) and generates the Reverb keys and `HEALTH_TOKEN`. The admin service runs migrations before each deploy, which needs a paid instance type. Render names a private service `cms-ssr` unless that name is taken: if the dashboard shows another, update `SSR_URL`.

### Fly.io

Three apps: `ssr`, `site`, and `admin`. Admin also runs the worker, the scheduler and the WebSocket server as process groups.

```sh
fly apps create my-cms-ssr && fly apps create my-cms-site && fly apps create my-cms-admin
fly mpg create                                   # Postgres; or any Postgres you have
fly redis create                                 # Upstash Redis
fly secrets set --app my-cms-admin APP_KEY=... DATABASE_URL=... REDIS_URL=... REVERB_APP_ID=... REVERB_APP_KEY=... REVERB_APP_SECRET=... AWS_...=... BACKUP_BUCKET=...
fly secrets set --app my-cms-site  APP_KEY=... DATABASE_URL=... REDIS_URL=... REVERB_APP_ID=... REVERB_APP_KEY=... REVERB_APP_SECRET=... AWS_...=...
fly deploy --config deploy/fly/ssr.toml && fly ips allocate-v6 --private --app my-cms-ssr
fly deploy --config deploy/fly/admin.toml && fly scale count reverb=1 --app my-cms-admin
fly deploy --config deploy/fly/site.toml
fly ssh console --app my-cms-admin -C "app user:create-admin"
```

Rename `my-cms-*` in the three files first. The WebSocket server answers on port 8443 of the admin app's hostname. `fly storage create` makes a Tigris bucket: copy its endpoint, bucket name and keys into `AWS_ENDPOINT`, `AWS_BUCKET` and the `AWS_*` keys, and make a second, private one for `BACKUP_BUCKET`.

### AWS with ECS

For a fully managed AWS setup:

| Piece | AWS service |
| --- | --- |
| Images | ECR: push the main image and the SSR image |
| Postgres | RDS for PostgreSQL |
| Redis | ElastiCache for Valkey (`rediss://` in `REDIS_URL` when encryption in transit is on) |
| Media and backups | Two S3 buckets: media public, or behind CloudFront (`MEDIA_URL`); backups private (`BACKUP_BUCKET`). Give the task role access instead of keys. |
| Site, admin, WebSockets | ECS Fargate services behind one Application Load Balancer, with a host rule for each name. Set the target group's health check to `/up`. |
| SSR | A Fargate service reachable only inside the VPC (Service Connect), as `SSR_URL` |
| Worker, scheduler | Fargate services with no load balancer, running `app queue:work` and `app schedule:work` |
| Migrations | A one-off task running `app migrate --force` before each deploy |
| Secrets | Secrets Manager, passed to the tasks as environment variables |
| Mail | SES as `MAIL_MAILER` |

Set `TRUSTED_PROXIES` to the VPC's range, which is where the load balancer connects from. Keep the WebSocket service at one task. To keep it simple, the [one-server setup](#one-server-with-https) on EC2 or Lightsail is the same app for much less.

## Docker Compose

```sh
cp docker/compose.env.example docker/compose.env   # set APP_KEY, DB_PASSWORD, REDIS_PASSWORD, REVERB_APP_*
docker compose --env-file docker/compose.env up --build
docker compose --env-file docker/compose.env run --rm -it admin app user:create-admin
```

Site at http://localhost:8000, admin at http://admin.localhost:8001/admin. Services: `db`, `redis`, `migrate` (one-off), `site`, `admin`, `worker`, `scheduler`, `ssr`, `reverb`, and optional `pgbouncer` and `meilisearch` with its `search-setup` step (profiles; see [Search](features/search.md#meilisearch)). It uses the same ports as `npm run dev`, so run one or the other.

## Prebuilt images

Building the image compiles Rust: minutes, and more memory than a small server has. Build on your own machine instead and let the server pull:

```sh
npm run images:push                          # ghcr.io/<owner>/<repo>:<git tag or commit>, and :latest
npm run images:push -- ghcr.io/acme/site --tag v1.2.0
```

It builds this checkout as it is (its modules and your own code) for `linux/amd64`, as two images: `<name>` (site, admin, worker, scheduler, migrations) and `<name>-ssr`. Pushing to GitHub's registry needs a token that may write packages: `gh auth refresh -s write:packages`, then `gh auth token | docker login ghcr.io -u <your GitHub login> --password-stdin`. A private repository's images are private too, so the server needs a read token (`docker login ghcr.io` there, with a token that has `read:packages`).

Then deploy without building:

- **Docker Compose** (and the [one-server setup](#one-server-with-https)): set `APP_IMAGE=ghcr.io/acme/site:v1.2.0` and `SSR_IMAGE=ghcr.io/acme/site-ssr:v1.2.0` in `docker/compose.env`, then `docker compose --env-file docker/compose.env pull` and `up -d --no-build`.
- **Fly.io**: `fly deploy --config deploy/fly/site.toml --image <image>` (and the same for admin and ssr). Fly pulls public images; for a private one, push to Fly's own registry instead: `fly auth docker`, then `npm run images:push -- registry.fly.io/<app>`.
- **Render and Railway**: make the services image-backed (Render: an "Existing image" service; Railway: a Docker image source) with the image and registry credentials.

## On any platform

| Service | Command / role |
| --- | --- |
| Release step | `app migrate --force` (directly against Postgres, never through PgBouncer) |
| Site | `APP_ROLE=site`, plus the SSR container (`docker/ssr.Dockerfile`) and `SSR_URL` |
| Admin | `APP_ROLE=admin` |
| Worker | `app queue:work` |
| Scheduler | `app schedule:work`, or `app schedule:run` every minute from cron / a Kubernetes CronJob / the platform's cron, or `SCHEDULE_IN_SERVER=true` on the admin instead of either |
| WebSockets | `app reverb:start`, or a managed Pusher-protocol service |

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
- A real `MAIL_MAILER`, or a provider under Admin → Settings → Email delivery
- `TRUSTED_PROXIES` behind a load balancer: its addresses, not `*`
- `APP_HOSTS` for any other name the app is reached on (`www.`, a platform's own domain): other hosts get `400`
- App ports reachable only through your proxy (Compose publishes them on `127.0.0.1`)
- `HEALTH_TOKEN` for monitoring
- `BACKUP_DISK` off the server, in a private bucket, with `BACKUP_ENCRYPTION_KEY` also kept somewhere other than the server and the bucket
- A restore practised from a real backup onto a spare database ([Practising a restore](operations.md#practising-a-restore))
- `REQUIRE_STAFF_2FA` left on, and the admin hostname behind a VPN or IP allowlist if you can
- Only the modules the site uses: each one is more to keep up to date (`npm run module:remove`, [Modules](modules.md))
- `EXAMPLES_ENABLED` unset
- No startup warnings in the logs
