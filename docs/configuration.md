# Configuration

Everything is set with environment variables (`.env` locally). Empty values count as unset. The full list with comments is in [.env.example](../.env.example); Docker uses [docker/compose.env.example](../docker/compose.env.example).

## Application

| Setting | Default | Effect |
| --- | --- | --- |
| `APP_NAME`, `APP_KEY`, `APP_ENV`, `APP_DEBUG`, `APP_URL` | | Framework basics; `APP_NAME` (Crustalis in `.env.example`) is the name in the admin and on email, and `APP_KEY` encrypts sessions and 2FA secrets. `APP_URL`'s host is the passkey domain, so it must be a name (`localhost`), not an IP address |
| `APP_ROLE` | `site` | `site`, `admin` or `all` (tests) |
| `SHOWCASE_MODE` | `false` | Run as a demo of the CMS on made-up data in a temporary SQLite file, where nothing is saved. Overrides the database, queue, mail and other settings ([Showcase mode](features/showcase.md)) |
| `SITE_URL` / `ADMIN_URL` | | How each service links to the other, and where emailed sign-in and reset links point: the admin's address for those asked for on the admin. Every email's header links to `SITE_URL` (else `APP_URL`) |
| `REGISTRATION_ENABLED` | `true` | Public sign-up (the accounts module's form, and new accounts through `social_login`) |
| `REQUIRE_STAFF_2FA` | `true` | Staff need 2FA to open the admin |
| `IMPERSONATION_MINUTES` | `60` | How long support staff may view the site as a customer |
| `REQUIRE_EMAIL_VERIFICATION` | `true` | Accounts confirm their email (a link) before the dashboard, API tokens or the admin; a changed address is confirmed again |
| `MAGIC_LINKS_ENABLED` | `true` | Offer a one-time sign-in link by email (the magic_links module) |
| `SOCIAL_PROVIDERS` | | Comma-separated `google`, `github`, `microsoft`; each needs `{PROVIDER}_CLIENT_ID` and `{PROVIDER}_CLIENT_SECRET`, with the callback `{APP_URL}/auth/{provider}/callback` registered at the provider (the social_login module) |
| `PASSWORD_BREACH_CHECK` | `true` | Refuse new passwords found in Have I Been Pwned (k-anonymity: only 5 hash characters are sent; accepted if the service is down) |
| `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` | unset | With both set, sign-up and the contact form also need a Cloudflare Turnstile check (refused if Cloudflare can't be reached) |
| `APP_LOCALE` / `APP_LOCALES` | `en` / `en,ja` | Default and offered languages |
| `TRUSTED_PROXIES` | | Load balancer IPs/CIDRs (or `*`) whose forwarded headers are believed |
| `APP_HOSTS` | | Host names the app also answers on (comma separated, such as `www.example.com`). Outside local development, a request for a host that isn't `APP_URL`'s, `SITE_URL`'s, `ADMIN_URL`'s, a site's or one of these gets `400`, so a forged `Host` header can't put another domain in emailed links. `/up` and `/health` answer any host |
| `HEALTH_TOKEN` | | Bearer token for the detailed `/health` check |
| `HEALTH_ALLOWED_IPS` | | IPs/CIDRs allowed to read `/health` without the token; with neither set, `/health` is 404. `/up` is always public. See [Operations](operations.md#uptime-and-health) |
| `HEALTH_MAX_FAILED_JOBS` | `10` | Failed jobs above this mark the queue `degraded` on `/health` |
| `HEARTBEAT_URL` | | Pinged by the scheduler every 5 minutes (`SCHEDULE_HEARTBEAT`), so a monitor notices when it stops |
| `UPDATE_CHECK_URL` | the CMS's GitHub releases | Where the daily update check (`SCHEDULE_UPDATE_CHECK`) asks for the releases: a GitHub releases API address (a "latest release" address asks for the list too). From GitHub it also asks for the comparison of this version's tag with the newest, for what an update changes here. The requests carry only the CMS version |
| `SENTRY_DSN` | | Report server errors (and, sampled, browser errors) to Sentry or a compatible service, scrubbed. See [Operations](operations.md#error-reporting) |
| `SENTRY_SAMPLE_RATE` / `SENTRY_FRONTEND_SAMPLE_RATE` | `1.0` / `0.1` | Share of server / browser errors sent; `SENTRY_FRONTEND_SAMPLE_RATE=0` keeps browsers from reporting (and the CSP unchanged) |
| `SENTRY_ENVIRONMENT` | `APP_ENV` | The environment errors are filed under |
| `PORT` | | When a platform sets it, the app listens on it on every interface |
| `SERVER_HOST` / `SERVER_PORT` | `127.0.0.1` / `8000` | Explicit bind address |
| `LOG_CHANNEL`, `LOG_LEVEL`, `LOG_FORMAT` | `stderr`, `info`, `text` | Where the log goes (`stderr`, `stdout`, `daily`, or several with commas), the lowest level written, and `text` or `json` lines. The Dockerfile for Railway sets `json` ([why](deployment.md#railway)) |

## Modules

Each installed module has a switch that turns it off without removing it; `npm run module:remove` removes the module, and its settings in `.env.example` with it. See [Modules](modules.md#the-modules-in-this-repository).

| Setting | Default | Effect |
| --- | --- | --- |
| `ANALYTICS_ENABLED` | `true` | Count page views and show them on the overview. Staff can also pause counting in Admin → Settings → Analytics. See [Operations](operations.md#analytics) |
| `ANALYTICS_BATCH_SIZE` / `ANALYTICS_FLUSH_SECONDS` | `25` / `10` | Page views kept in memory before they're written together, and the most seconds one waits. `1` writes each view at once |
| `SCHEDULE_ANALYTICS` | `*/10 * * * *` | When `analytics:aggregate` rolls page views up into daily totals and deletes old raw views (cron, UTC, or `off`) |
| `AI_ENABLED` | `true` | Offer the writing assistant in the page editor once a provider is set up under Admin → Settings → AI ([AI writing assistant](features/ai.md)) |
| `AI_PER_MINUTE` | `10` | Suggestions each person may ask for per minute |
| `API_ENABLED` | `true` | Serve the API under `/api`, its docs, Settings → API tokens and Admin → Settings → API |
| `SCHEDULE_API_PRUNE` | `20 4 * * *` | When `api:prune` deletes the answers kept a day for `Idempotency-Key` retries (cron, UTC, or `off`) |
| `CALENDAR_ENABLED` | `true` | Serve Admin → Calendar |
| `COMMENTS_ENABLED` | `true` | Show comments under pages, and Admin → Comments |
| `CONSENT_ENABLED` | `true` | Load third-party scripts after visitors agree, and list them under Admin → Settings → Scripts ([Third-party scripts](features/third-party-scripts.md)) |
| `CONTACT_ENABLED` | `true` | Serve `/contact` and Admin → Messages |
| `CSP_REPORTS_ENABLED` | `true` | Ask browsers to report policy violations to `/csp-reports`, and list them under Admin → CSP reports |
| `EMAIL_ENABLED` | `true` | Serve Admin → Email and send template email (see [Email templates](features/email.md)) |
| `EMAIL_PER_MINUTE` | `60` | Template emails sent per minute for each site, by everything that sends through the email module |
| `EXAMPLES_ENABLED` | `false` (`true` in `.env.example`) | Serve `/examples` and `/admin/examples`. Leave it off in production |
| `EXPORTS_ENABLED` | `true` | Admin lists can be downloaded as Excel or CSV ([Exports](features/exports.md)) |
| `MAPS_ENABLED` | `true` | The map block, `/maps/places.json` and address search ([Maps](features/maps.md)) |
| `EVENTS_ENABLED` | `true` | The event type, `/events`, its calendar feeds and sign-ups ([Events](features/events.md)) |
| `FEATURE_FLAGS_ENABLED` | `true` | Flags and experiments work; off, every flag is off and each experiment block shows its first version ([Feature flags](features/feature-flags.md)) |
| `FEEDS_ENABLED` | `true` | Serve `/feed.xml` and each tag's feed, and link the site feed from every page |
| `FONTS_ENABLED` | `true` | Use the fonts chosen under Admin → Settings → Fonts. Off, pages use the visitor's system fonts |
| `FORMS_ENABLED` | `true` | Serve the forms on the site (`/forms/<slug>`) and Admin → Forms |
| `IMPORT_ENABLED` | `true` | Serve Admin → Import and redirect imported content's old addresses |
| `INSIGHTS_ENABLED` | `true` | Count requests, slow queries, jobs, scheduled tasks and errors, show them under Admin → System → Insights and Log, and serve `/metrics` ([Insights](features/insights.md)) |
| `INSIGHTS_SLOW_REQUEST_MS` / `INSIGHTS_SLOW_QUERY_MS` | `1000` / `100` | A request taking at least this long counts as slow; queries faster than this aren't counted |
| `INSIGHTS_FLUSH_SECONDS` | `10` | How often each process writes what it counted |
| `INSIGHTS_KEEP_DAYS` | `7` | Counts and errors older than this are deleted by `insights:prune` (with `SCHEDULE_PRUNE`) |
| `LINK_CHECKER_ENABLED` | `true` | Check the links in published pages and serve Admin → Broken links |
| `SCHEDULE_LINKS` | `0 4 * * *` | When `links:check` runs (cron, UTC, or `off`) |
| `LINK_CHECK_CONCURRENCY` / `LINK_CHECK_HOST_DELAY_MS` / `LINK_CHECK_TIMEOUT_SECONDS` | `4` / `1000` / `10` | The link checker: hosts checked at once, the pause between requests to one host, and each request's time limit |
| `LINK_CHECK_IGNORE` | | Path prefixes on the site the link checker skips (a module's own routes, say), comma-separated |
| `MCP_ENABLED` | `true` | Serve the MCP server at `/api/mcp`, its OAuth endpoints and Settings → AI assistants (see [AI assistants](ai-assistants.md)) |
| `MENUS_ENABLED` | `true` | Draw the menus on the site and edit them under Admin → Menus. Off, the site shows a Home link |
| `NEWSLETTER_ENABLED` | `true` | Serve sign-up on the site (`/newsletter`) and Admin → Newsletter |
| `NEWSLETTER_PER_MINUTE` | `60` | Campaign emails queued per batch, a minute apart (`EMAIL_PER_MINUTE` caps what goes out) |
| `NOTIFICATIONS_ENABLED` | `true` | Deliver notices in the admin and by email, and serve Admin → Notifications ([Notifications](notifications.md)) |
| `NOTIFICATIONS_KEEP_DAYS` | `90` | Delete read notifications after this many days (unread ones after a year) |
| `NOTIFICATIONS_DIGEST_AT` | `0 8 * * *` | When the daily digest goes to people who chose one (cron); `off` stops it |
| `PLUGINS_ENABLED` | `true` | Serve Admin → System → Plugins and use the plugins switched on for each site (see [Plugins](features/plugins.md)) |
| `PLUGINS_TRUSTED_KEYS` | | Base64 ed25519 public keys, comma-separated, whose signatures make a plugin package installable |
| `PLUGINS_ALLOW_UNSIGNED` | `false` | Accept unsigned plugin packages, for writing plugins locally |
| `PLUGINS_SIGNING_KEY` | | The private key `plugins:pack` signs packages with, from `plugins:keygen`. Only where packages are built, never on the server |
| `PREVIEWS_ENABLED` | `true` | Let staff make preview links, and serve them |
| `RATE_LIMITS_ENABLED` | `true` | Apply the limits staff set under Admin → Settings → Rate limits, and serve that screen |
| `ROUTES_ENABLED` | `true` | Apply the routes module's language rules, slug settings and tidying ([Addresses](features/addresses.md)) |
| `ROUTES_LANGUAGE_PREFIX` | `others` | `all` gives the default language a prefix too: `/en/pages/about` |
| `ROUTES_LANGUAGE_NAMES` | *(empty)* | Other names for languages in addresses: `ja:jp` puts Japanese pages at `/jp/…` |
| `ROUTES_ADDRESS_LANGUAGE` | `true` | Show the interface in the language an item's address names |
| `REDIRECTS_ENABLED` | `true` | Apply redirects, count 404s, and serve Admin → Redirects and Admin → 404 log |
| `SEARCH_ENABLED` | `true` | Serve `/search` and show the search link in the site's header |
| `WEB_APP_ENABLED` | `true` | Offer the site as an installable app, with an offline page |
| `WEBHOOKS_ENABLED` | `true` | Serve Admin → Webhooks and send changes to them |

## Tracing (OpenTelemetry)

Every request, queued job, scheduled task, database query, cache call, outgoing HTTP request and email is a span, exported over OTLP to Jaeger, Grafana Tempo, Honeycomb, Sentry or any other collector once an endpoint is set. Nothing is exported until then, and a collector that's down never slows the app.

| Setting | Effect |
| --- | --- |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | Collector base URL (`/v1/traces` is added), e.g. `http://localhost:4318` |
| `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` | The full traces URL instead (Sentry gives you one) |
| `OTEL_EXPORTER_OTLP_HEADERS` | API keys and the like: `x-api-key=secret` |
| `OTEL_SERVICE_NAME` | Defaults to `APP_NAME`; set `cms-site` and `cms-admin` to tell the services apart |
| `OTEL_RESOURCE_ATTRIBUTES` | e.g. `deployment.environment.name=production` |
| `OTEL_TRACES_SAMPLER`, `OTEL_TRACES_SAMPLER_ARG` | Keep a share of traces on busy sites: `parentbased_traceidratio` and `0.1` |
| `OTEL_SDK_DISABLED` | `true` stops exporting without removing the settings |

Try it locally with `docker run --rm -p 4318:4318 -p 16686:16686 jaegertracing/jaeger` and open `http://localhost:16686`.

Spans leave out query values, Redis arguments and email contents, but they do include request paths. A few paths carry one-time tokens (password reset, email sign-in links, email verification, impersonation hand-over); all expire within the hour and most work only once, but treat your tracing backend as sensitive and send traces only to one you control or trust.

## Database

| Setting | Effect |
| --- | --- |
| `DB_CONNECTION`, `DATABASE_URL` | SQLite locally, Postgres in production |
| `DB_MAX_CONNECTIONS` | Pool size per instance |
| `DB_ACQUIRE_TIMEOUT`, `DB_IDLE_TIMEOUT`, `DB_MAX_LIFETIME` | Pool timeouts in seconds |
| `DB_READ_HOSTS`, `DB_WRITE_URL`, `DB_STICKY` | Read replicas |

## Cache, sessions, queue

| Setting | Effect |
| --- | --- |
| `CACHE_STORE` | `database`, `redis`, `memory` |
| `SESSION_DRIVER`, `SESSION_LIFETIME`, `SESSION_ENCRYPT`, `SESSION_COOKIE` | Sessions |
| `QUEUE_CONNECTION` | `database`, `redis`, `sync` |
| `REDIS_URL`, `REDIS_DB`, `REDIS_CACHE_DB` | Redis or Valkey |

## Storage and CDN

| Setting | Default | Effect |
| --- | --- | --- |
| `MEDIA_DISK` | `public` | Where uploads go (`s3` for object storage) |
| `MEDIA_URL` | | Public address of media on a bucket or CDN |
| `ASSET_URL` | | CDN for `public/build` |
| `IMAGE_PROVIDER` | `local` | Who resizes media-library images: `local` (`/img` on this server), or with the image_providers module `imgproxy`, `cloudflare`, `imgix` or `bunny` (see [Content → Image providers](content.md#image-providers)) |
| `IMAGE_FORMATS` | `webp` | Formats offered ahead of the upload's own: `webp`, `avif,webp`, `avif` or `none` (see [Content → Formats](content.md#image-providers)) |
| `IMGPROXY_URL`, `IMGPROXY_KEY`, `IMGPROXY_SALT` | | The imgproxy server and its signing key and salt (hex, as imgproxy takes them) |
| `CLOUDFLARE_IMAGES_URL` | | The Cloudflare zone that resizes images, when it isn't the site's own |
| `IMGIX_URL`, `IMGIX_TOKEN` | | The imgix Web Folder source's domain and its secure URL token |
| `BUNNY_URL` | | The bunny.net pull zone with Bunny Optimizer on |
| `BACKUP_DISK` / `BACKUP_KEEP` | `local` / `14` | Where backups go, how many to keep |
| `BACKUP_KEEP_DAYS` | `0` | Also delete backups older than this (0: by count only); the newest is always kept |
| `BACKUP_OFFSITE_DISK` | | A second disk every backup is copied to, usually `backups` |
| `BACKUP_S3_BUCKET`, `BACKUP_S3_REGION`, `BACKUP_S3_ENDPOINT`, `BACKUP_S3_KEY`, `BACKUP_S3_SECRET`, `BACKUP_S3_PATH_STYLE` | | The private `backups` disk; without `BACKUP_S3_KEY`/`_SECRET`/`_REGION`/`_ENDPOINT` it uses the `AWS_*` ones. `BACKUP_BUCKET` still works for the bucket |
| `BACKUP_ENCRYPTION_KEY` | | Encrypt every backup (AES-256-GCM) before it's stored; `backup:key` makes one. Keep a copy away from the server |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_DEFAULT_REGION`, `AWS_BUCKET`, `AWS_ENDPOINT`, `AWS_URL`, `AWS_USE_PATH_STYLE_ENDPOINT` | | The `s3` disk (S3, R2, B2, MinIO, Spaces…) |

Buckets need the server built with the `s3` Cargo feature. The Docker images (`Dockerfile`, `docker/railway/app.Dockerfile`) are; `cargo build` and `cargo run` leave it out, because the AWS SDK behind it takes a large share of a first build. To use a bucket from a server you build yourself, or in development, build with `--features s3` (`cargo run --features s3`, `cargo build --release --features s3`). A server without it logs an error at startup when `FILESYSTEM_DISK`, `MEDIA_DISK`, `BACKUP_DISK` or `BACKUP_OFFSITE_DISK` names a bucket.

## Search

| Setting | Default | Effect |
| --- | --- | --- |
| `SEARCH_ENGINE` | `database` | `database`, `meilisearch`, `typesense`, `turbopuffer` or `discard` |
| `SEARCH_QUEUE` | `false` | Sync a dedicated engine's index from the queue |
| `SEARCH_PREFIX` | | Prefix index names on a shared search service |
| `MEILISEARCH_HOST` | `http://localhost:7700` | Where Meilisearch answers, with `SEARCH_ENGINE=meilisearch` |
| `MEILISEARCH_KEY` | | Its master key; 16 characters or more in production |

With a dedicated engine, `search:setup` creates and fills the indexes ([Search](features/search.md#meilisearch)).

## Rendering

| Setting | Effect |
| --- | --- |
| `INERTIA_SSR` | Server-render site pages |
| `SSR_URL` | Where the SSR server runs when it's a separate container |

## Realtime

`BROADCAST_CONNECTION`, `REVERB_APP_ID`, `REVERB_APP_KEY`, `REVERB_APP_SECRET`, `REVERB_HOST`, `REVERB_PORT`, `REVERB_SCHEME`, `REVERB_PUBLIC_URL`. See [Realtime](realtime.md).

## Schedule

| Setting | Default | Task |
| --- | --- | --- |
| `SCHEDULE_IN_SERVER` | `false` | Not a task: the admin's server (`APP_ROLE=admin` or `all`) runs the scheduled tasks, so a small site needs no scheduler process. Needs a shared cache (`CACHE_STORE` of `database` or `redis`). The Dockerfile for Railway sets it |
| `SCHEDULE_PRUNE` | `0 3 * * *` | Empty the 30-day trash, prune the audit log |
| `SCHEDULE_BACKUP` | `30 3 * * *` | Database backup |
| `SCHEDULE_QUEUE_FLUSH` | `0 0 * * 0` | Forget failed jobs older than 30 days |
| `SCHEDULE_PUBLISH` | `* * * * *` | Refresh the site's caches when a scheduled page goes live |
| `SCHEDULE_HEARTBEAT` | `*/5 * * * *` | Ping `HEARTBEAT_URL` (only when it's set) |
| `SCHEDULE_UPDATE_CHECK` | `40 4 * * *` | Ask `UPDATE_CHECK_URL` for the newest CMS release ([Versions and upgrading](upgrading.md#knowing-when-theres-a-release)) |

Cron expressions in UTC, or `off`. Modules add their own: `SCHEDULE_ANALYTICS` and `SCHEDULE_LINKS`, under [Modules](#modules).

## Mail

`MAIL_MAILER`, `MAIL_FROM_ADDRESS`, `MAIL_FROM_NAME`, `RESEND_API_KEY`. Password reset mail is queued. A provider chosen under Admin → Settings → Email delivery replaces these without a redeploy ([Email delivery](features/email-delivery.md)). Backup providers, bounce webhooks and the MJML compiler are set in the admin too (Settings → Email delivery, Admin → Email), not here. `SMS_*`, `TELNYX_*` and `SLACK_*` are the framework's notification channels, unused by the CMS; chat notices go to the webhook addresses people add ([Notifications](notifications.md)).
