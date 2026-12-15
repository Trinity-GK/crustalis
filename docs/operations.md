# Operations

Production extras for running the CMS unattended: off-site encrypted backups, uptime and heartbeat monitoring, error reporting, and page-view analytics. The first three are configured by environment variables, off by default, and need something set up on your side, listed under **What you set up** in each section. Analytics is on by default and needs nothing. Every setting is also in [Configuration](configuration.md) and `.env.example`.

`laravel doctor` (or `cargo run -- doctor`) and the startup logs in production warn about any of these that are switched on but can't work.

## Off-site backups

Backups (`backup:run`, daily at 03:30 by `SCHEDULE_BACKUP`, or **Admin → System → Back up now**) are stored on `BACKUP_DISK`, by default this server's private storage. A server that's lost takes those with it, so copy every backup to object storage somewhere else as well:

```ini
BACKUP_OFFSITE_DISK=backups
BACKUP_S3_BUCKET=acme-cms-backups
BACKUP_S3_REGION=auto
BACKUP_S3_ENDPOINT=https://<account>.r2.cloudflarestorage.com
BACKUP_S3_KEY=...
BACKUP_S3_SECRET=...
BACKUP_ENCRYPTION_KEY=...   # from `laravel backup:key`
BACKUP_KEEP=14
BACKUP_KEEP_DAYS=30
```

- **`backups` disk.** `BACKUP_S3_*` describe a private bucket on any S3-compatible service: AWS S3, Cloudflare R2, Backblaze B2 (`https://s3.<region>.backblazeb2.com`), MinIO (`BACKUP_S3_PATH_STYLE=true`). Settings you leave out come from the media bucket's `AWS_*`, so a second bucket on the same account only needs `BACKUP_S3_BUCKET`. It's built on the framework's storage layer (`config/filesystems.rs`), the same S3 client media uses; nothing extra is compiled in.
- **Encryption.** With `BACKUP_ENCRYPTION_KEY` (32 random bytes, base64), each dump is encrypted with AES-256-GCM before it's written anywhere, local copy included, and named `*.enc`. The provider sees only ciphertext, and a changed or truncated file fails to decrypt instead of restoring garbage. The key is separate from `APP_KEY` so that rotating one doesn't strand the other. This uses the `aes-gcm` crate, already in the dependency tree through the framework.
- **Retention.** After each backup, each disk keeps the newest `BACKUP_KEEP` and, with `BACKUP_KEEP_DAYS`, drops anything older than that many days. The newest backup is never deleted. If you'd rather the provider handle retention (an R2 or S3 lifecycle rule, B2 lifecycle settings, or object lock for immutable copies), keep `BACKUP_KEEP` high and set the rule on the bucket.
- **Status.** The outcome of the last upload is shown on **Admin → System** and kept in the cache. A failed upload keeps the local backup, makes `backup:run` exit with an error (so the scheduler logs it and the error tracker gets it), and adds a warning to `doctor` and the startup logs.

### Restoring

```sh
laravel backup:list --offsite
laravel backup:restore backup-20261208-033000-k3j….dump.enc --offsite
```

`--offsite` fetches from the bucket, which is what you need on a fresh server after losing the old one. Encrypted backups are decrypted with `BACKUP_ENCRYPTION_KEY`, so the new server needs the same key. The database as it is now is saved as a backup first, as with any restore.

To read a backup elsewhere without the app, the file format is: the 10 bytes `CMSBACKUP1`, a 12-byte nonce, then the AES-256-GCM ciphertext with its 16-byte tag.

### What you set up

1. A **private** bucket (never the public media bucket: the startup checks flag that) at a different provider or region from the server.
2. An access key that can only list, read, write and delete in that bucket. If you use a provider lifecycle rule or object lock instead of `BACKUP_KEEP`, the key doesn't need delete.
3. An encryption key from `laravel backup:key`, stored in your password manager or secrets vault as well as in the server's environment. **Without it, encrypted backups can't be restored.** Don't keep it in the bucket.
4. Now and then, a test restore on a spare database (below). A backup you haven't restored is a hope, not a backup.

### Practising a restore

Migrations only go forward, so a backup is the only way back from a bad update. Prove yours restores before you rely on it, and again after changing how backups are made:

1. Make a spare, empty database: on the same server under another name, or a throwaway one on your host.
2. In a copy of the site's environment, point `DATABASE_URL` at it and keep `BACKUP_ENCRYPTION_KEY` and the `BACKUP_S3_*` settings.
3. Restore last night's backup into it, as you would after losing the server, and bring it up to this version:

    ```sh
    laravel backup:list --offsite
    laravel backup:restore backup-20261208-033000-k3j….dump.enc --offsite --force
    laravel migrate --force
    ```

4. Start the app on it and check that recent content, users and media are there. Then drop the spare database.

Write down how long it took: that is how long the site would be down.

The commands themselves are proved by `npm run drill:restore` (SQLite) and `npm run drill:restore -- --postgres` (PostgreSQL, in Docker), which CI runs too: on a throwaway database with the demo content, they take an encrypted backup, change the data, restore, and check that every row of every table is back as it was, then undo the restore with the copy it saved first.

## Load testing

Before a launch or a campaign, find out how much traffic the site takes and where it slows down, on a staging site set up like production (same instance sizes, database, cache and page cache settings). Never run it against a site you don't run.

```sh
npm run load-test -- https://staging.example.com                       # 20 visitors for 30 seconds
npm run load-test -- https://staging.example.com --visitors 100 --seconds 120
npm run load-test -- https://staging.example.com --path / --path /blog --path "/search?q=welcome"
```

Without `--path` it opens the home page, the sitemap and up to eight pages the sitemap lists. It prints requests per second, the share that failed, and the 50th, 95th and 99th percentile times for each address. With `--max-p95 <ms>` or `--max-errors <percent>` it exits with an error above them, so a pipeline can stop a release that made pages slower.

Each visitor asks for the next page as soon as the last one answered, from one machine: run it close to the site, and treat the numbers as what the site serves flat out, not as a count of real visitors (who wait between pages). Sign-in, search and forms limit each address, so a `429` there means the rate limit worked, not that the site is full. While it runs, watch the database's connections and CPU, and `/health`: what gives way first is what to scale ([Scaling out](deployment.md#scaling-out)).

## Uptime and health

| Route | For | Who can call it | Answers |
| --- | --- | --- | --- |
| `GET /up` | Liveness: is the process serving? Load balancers, container health checks, public uptime monitors | Anyone | `200` while the app is up. No checks, no details |
| `GET /health` | Readiness: can it do its job? Alerting on dependencies | `Authorization: Bearer $HEALTH_TOKEN`, or an address in `HEALTH_ALLOWED_IPS` | JSON with `status` (`ok`, `degraded`, `down`) and one entry each for the database, cache, queue and storage; `503` when something is down |

`/health` is a `404` until `HEALTH_TOKEN` or `HEALTH_ALLOWED_IPS` is set, and a `401` for anyone else. Its body has statuses, timings and counts only. Error messages, hostnames and versions never appear: a failing check is logged (and reported, with error reporting on) and only shows as `down`. It's `no-store`, so no cache keeps it.

`HEALTH_ALLOWED_IPS` takes IPs and CIDR ranges (`203.0.113.7, 10.0.0.0/8, 2001:db8::/32`), for monitors that can't send headers. Behind a load balancer, set `TRUSTED_PROXIES` so the visitor's address is the one checked.

### Heartbeat

`HEARTBEAT_URL` turns on a dead man's switch for the scheduler: `heartbeat:ping` runs every five minutes (`SCHEDULE_HEARTBEAT`) and requests the URL. When the pings stop, because the scheduler crashed, its container was never started or its locks are stuck, the monitor raises an alert. Without it, a dead scheduler shows nothing until you notice backups stopped. The URL is treated as a secret: failures are logged by HTTP status only.

### What you set up

- **UptimeRobot, Better Stack, Pingdom…**: an HTTP monitor on `https://your-site/up` (and on the admin host's `/up`) expecting `200`. For dependencies, a second monitor on `/health` that sends the bearer token, or allow the monitor's published IP ranges in `HEALTH_ALLOWED_IPS`, expecting `200` and, where supported, the keyword `"status":"ok"`.
- **Heartbeat**: a heartbeat or cron monitor (Better Stack heartbeats, Healthchecks.io, Cronitor, UptimeRobot heartbeat) with a period of 5 minutes and a grace period of about 10. Put its ping URL in `HEARTBEAT_URL`.

## Error reporting

With `SENTRY_DSN`, server failures (every 5xx error, plus anything passed to `laravel::report`) are sent to Sentry or anything that speaks its protocol: self-hosted Sentry, GlitchTip, Bugsink. Browser errors from both the site and the admin panel are sent too, sampled by `SENTRY_FRONTEND_SAMPLE_RATE`.

No SDK is involved: the app posts events to the DSN's envelope endpoint with the framework's HTTP client, and the browsers use a small reporter in `resources/js/shared/error-reporting.ts` (about 2 KB) instead of `@sentry/browser` (tens of KB on every page of the site). The trade-off is fewer features: no performance tracing (use the [OpenTelemetry](configuration.md#tracing-opentelemetry) export for that), breadcrumbs or session replay.

**What's sent**: the error's type and message, where it happened (server: file and line; browser: a stack trace without query strings), the service (`site` or `admin`), the environment and the release. Messages are scrubbed first: email addresses, credentials in URLs, `password=`/`token=`/`secret=`-style values, `Bearer` tokens and long token-like strings are replaced.

**What's never sent**: request bodies, headers, cookies, query strings or fragments, the signed-in user, IP addresses (the reporter sends no user; set **Settings → Security & Privacy → Prevent storing IP addresses** in Sentry for its own logs too), form contents.

**Volume**: `SENTRY_SAMPLE_RATE` samples server errors (default all of them), and at most 30 are sent per minute per process. Each page load sends at most 5 browser errors.

**Content Security Policy**: the DSN's origin is added to `connect-src` only while browser reporting is on. `SENTRY_FRONTEND_SAMPLE_RATE=0` reports server errors only and leaves the policy as it was.

### What you set up

1. A project in Sentry (platform "Other" is fine) or GlitchTip/Bugsink, and its DSN in `SENTRY_DSN`.
2. In the project's settings, turn on the server-side data scrubbers and IP address storage prevention as a second line of defence, and set up alert rules.
3. If you serve the site with `APP_DEBUG=false` behind a CDN that adds its own CSP, allow the DSN's origin there too.

## Analytics

The `analytics` module (installed by default) counts page views on the public site itself and shows them on the admin overview to staff with the **View site analytics** permission (`analytics.view`): views and visitors for the last 7 and 30 days, and for the last 30 days the top pages, referring sites, countries and campaigns, each goal's visitors and the pages with the slowest Web Vitals ([Analytics](features/analytics.md)). Staff pause it under **Admin → Settings → Analytics → Count page views**; `ANALYTICS_ENABLED=false` switches the module off, and `npm run module:remove analytics` removes it.

It needs no consent banner because nothing personal is stored or sent anywhere:

- **No cookies or third parties.** Views are counted on the server as pages are served. Goals and Web Vitals are sent by the site's own script, to the site, with `sendBeacon`. The server fetches the country database from DB-IP (or MaxMind) and sends it nothing about visitors.
- **Only the country.** A view's country is looked up in that database on the server from the address, which is then dropped. Private addresses have none.
- **No addresses or browsers.** A visitor is a SHA-256 hash of the IP address, browser string and site under a salt that's random each day and kept only in the cache (it expires after two days). The same person counts once a day; the next day they get a different hash, and once the salt is gone no hash can be traced back. "Visitors" over 7 or 30 days are those daily counts added up.
- **Only the referring site's host** (`news.example.org`), never the full URL with its query.

**What's counted**: successful `GET`s of HTML pages and Inertia visits on the site. **What isn't**: the admin panel, account screens (`/login`, `/settings`, ...), feeds, files, errors, prefetches, bots and scripts (by browser string, including any that don't claim to be a browser), and signed-in staff who can open the admin panel.

**Campaigns**: a view whose address has `utm_source`, `utm_medium` or `utm_campaign` keeps those three, lowercased and cut to 100 characters, and they're counted per day as views and visitors. Other query parameters are never kept.

**Goals** (Admin → System → Goals, permission `analytics.goals`, up to 50 per site): a page reached, counted from that page's views; or a link or button clicked (by the link's address or its `data-goal` name) or a form sent (`form:<slug>`, reported once the server accepted it), reported by the browser by the goal's id. The server counts a reported goal only if it's one of the site's own, for visitors that page views count. A goal counts once per page shown; its visitors are counted like the site's, once a day each. Removing a goal deletes what it counted. Experiments (`feature_flags`) take the same kinds of goal.

**Web Vitals** (`ANALYTICS_WEB_VITALS`): browsers send LCP, INP and CLS when the visitor leaves the page, for the path they opened. Unknown metrics, negative or impossible values (over 120 s, or a CLS over 100) and paths that aren't counted are ignored. Each day keeps the nearest-rank 75th percentile per page and metric with its number of samples; the overview combines days weighted by samples and shows the five pages with the slowest LCP. Good and poor follow Google: LCP 2.5 s and 4 s, INP 200 ms and 500 ms, CLS 0.1 and 0.25.

**How it's stored**: views are kept in memory and written to `page_views` in batches (`ANALYTICS_BATCH_SIZE`, default 25, or once the oldest is `ANALYTICS_FLUSH_SECONDS` old, default 10), so a page view usually costs no database write. A restart loses at most one unwritten batch per process. The scheduler's `analytics:aggregate` (`SCHEDULE_ANALYTICS`, every 10 minutes) rolls them up into daily totals per path (`page_view_totals`) and per referrer (`page_view_referrers`), and per country, campaign, goal and page's Web Vitals, then deletes raw rows from before yesterday. `analytics:geoip` (`SCHEDULE_ANALYTICS_GEOIP`, daily) fetches the country database when it's missing or 30 days old, checks it's a country database before replacing the old one, and each process reloads it within five minutes. The overview reads the totals, so it lags by up to one run plus one batch. Totals are kept until you delete them.
