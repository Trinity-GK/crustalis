# Crustalis

Crustalis is a CMS built on Laravel for Rust, Inertia and Vue 3 ([github.com/Trinity-GK/crustalis](https://github.com/Trinity-GK/crustalis)), deployed as **two services from one image**:

| Service | `APP_ROLE` | Serves | Frontend |
| --- | --- | --- | --- |
| Site | `site` | Public pages, sign-up, customer accounts | Tailwind + typography and a UI kit: shadcn-vue, Reka UI, Nuxt UI, PrimeVue, Vuetify, plain Tailwind or none (`resources/js/site`) |
| Admin | `admin` | `/admin`, staff sign-in and account settings (the `admin` module) | Nuxt UI (`modules/admin/resources/js/admin`) |

Both share the models, policies, migrations and business rules in `src/`. Each service registers only its own routes, renders only its own bundle, and sends its own content security policy. The same image also runs `migrate --force`, `queue:work` and `schedule:work`.

**Documentation:** the [feature guide](docs/features/README.md) explains every feature with steps for staff and examples for developers. [docs/](docs/README.md) covers getting started, architecture, content, security, the frontend, languages, realtime, configuration (including OpenTelemetry tracing), deployment, upgrading, testing the examples and modules. Changes are listed in the [CHANGELOG](CHANGELOG.md). The [roadmap](docs/roadmap.md) lists what the next versions bring.

## Getting started (local)

A new site starts with `npx github:Trinity-GK/create-cms my-site`, which does all of this for you ([Getting started](docs/getting-started.md#a-new-site-from-the-cms)). In a clone of this repository:

```sh
npm run setup                        # checks the tools, picks a preset and modules, makes .env, builds, migrates
cargo run -- db:seed                 # sample "Welcome" page only, no users
cargo run -- user:create-admin       # prompts for name, email and password
npm run dev                          # site, admin, queue worker and Vite
```

- Site: http://127.0.0.1:8000
- Admin: http://localhost:8001

You need git, Node 22.18+ (or 24.11+, 26+) and Rust 1.100+ with its C linker. `npm run setup` checks them first and, for anything missing, prints the command that installs it on your system and offers to run it. The first build takes several minutes; if setup stops partway, run it again and it picks up where it stopped. See [Requirements](docs/getting-started.md#requirements).

The two use different hostnames so their cookies stay separate, as they would on separate domains. Local development uses SQLite.

To try every screen with sample data, seed the demo accounts and content (local only; it refuses to run in production): `cargo run -- db:seed demo`. It creates an admin, an editor, a writer who can't publish and a customer, all with the password in [database/seeders/demo.rs](database/seeders/demo.rs) and no 2FA, plus, from the pages module, a translated page, a draft, a trashed page and a change waiting for approval. Set `REQUIRE_STAFF_2FA=false` to open the admin panel with them.

## Docker

```sh
cp docker/compose.env.example docker/compose.env    # set APP_KEY, DB_PASSWORD, REDIS_PASSWORD and the REVERB_APP_* values
docker compose --env-file docker/compose.env up --build
docker compose --env-file docker/compose.env run --rm -it admin app user:create-admin
```

This runs Postgres, Redis, a one-off `migrate` job, and the `site`, `admin`, `worker`, `scheduler`, `ssr` and `reverb` (WebSockets, port 8080) containers. The site is at http://localhost:8000 and the admin at http://admin.localhost:8001. Uploaded images are on the `media` volume, which both web services mount; backups are on the `backups` volume. Redis holds the cache, sessions and queue, so `docker compose up --scale site=3` just works behind a load balancer.

## Deploying anywhere

It's one image (or one binary plus `public/`) configured entirely by environment variables, so it runs the same on Docker/Compose, Kubernetes, Railway, Render, Fly.io, Cloud Run, Heroku-style platforms or a plain VM with systemd. `deploy/` has ready setups for one server with HTTPS (EC2, Lightsail, Hetzner...), Railway, Render and Fly.io, and [docs/deployment.md](docs/deployment.md#choosing-a-host) compares them.

| Concern | How | Settings |
| --- | --- | --- |
| Port | Listens on `PORT` when the platform sets it (on every interface), else `SERVER_PORT`/`SERVER_HOST`, else 8000 | `PORT`, `SERVER_PORT`, `SERVER_HOST` |
| Services | Same image, different role/command: web `APP_ROLE=site` / `admin`, `app queue:work`, `app schedule:work`, `app migrate --force` as a release/pre-deploy step | `APP_ROLE` |
| Cache, sessions, queue | Redis (or Valkey) is the standard; `database` works without it | `REDIS_URL`, `CACHE_STORE`, `SESSION_DRIVER`, `QUEUE_CONNECTION` |
| Database pool | `instances × DB_MAX_CONNECTIONS` must stay under Postgres' limit; above that, put PgBouncer in front (transaction mode, `max_prepared_statements` > 0; `compose.yaml` has a `pgbouncer` profile). Run migrations against Postgres directly. Read replicas: `DB_READ_HOSTS`. | `DB_MAX_CONNECTIONS`, `DB_ACQUIRE_TIMEOUT`, `DB_IDLE_TIMEOUT`, `DB_MAX_LIFETIME` |
| Media & backups | Local disks need one shared volume; with more than one server use any S3-compatible store (S3, R2, B2, MinIO, Spaces). Media is served from its bucket, so it's public: backups go to a second, private bucket | `MEDIA_DISK=s3`, `BACKUP_DISK=backups`, `BACKUP_BUCKET`, `AWS_*` |
| CDN | Media from `MEDIA_URL` (bucket or CDN); built JS/CSS from `ASSET_URL`; both are added to the CSP. Hashed assets and media get `Cache-Control: immutable`; pages are `private, no-cache`, so a CDN in front of the whole site caches only what's safe to share | `MEDIA_URL`, `ASSET_URL` |
| Scheduler | Either a long-running `schedule:work` service, or `schedule:run` every minute from cron / a Kubernetes CronJob / the platform's cron. Each task takes a cache lock, so extra runners never double-run anything | `SCHEDULE_PRUNE`, `SCHEDULE_BACKUP`, `SCHEDULE_QUEUE_FLUSH`, `SCHEDULE_PUBLISH` (cron, UTC, or `off`) |
| Health | `/up` for load balancers; `/health` (bearer token) checks database, cache, queue and storage | `HEALTH_TOKEN` |
| WebSockets | Any Pusher-protocol server: the bundled `reverb:start` (one process, connections in memory), Laravel Cloud's managed Reverb, Pusher, or another compatible server. The app publishes to `REVERB_HOST`; browsers connect to `REVERB_PUBLIC_URL`, learned at runtime | `BROADCAST_CONNECTION=reverb`, `REVERB_*` |

`schedule:list` shows each task's next run. In production the app logs a warning at startup for any setting that only works on a single server (an in-memory cache, file sessions, a local media or backup disk).

Roles are records with permissions: `user`, `editor` and `admin` are built in, and admins can add more at `/admin/roles`. The full rule set, with the test that proves each rule, is in [docs/business-rules.md](docs/business-rules.md).

## What's included

| Area | Where |
| --- | --- |
| Sign-up, sign-in, password reset, TOTP 2FA, bot protection (honeypot + timing, optional Turnstile) | site and admin |
| Password confirmation before sensitive actions (3 hours) | `/confirm-password` |
| Signed-in devices, sign out one or all others | `/settings/sessions` |
| Personal API tokens (hashed, expiring) and `/api/me`, `/api/pages` (the `api` module) | `/settings/api-tokens` (site) |
| Pages in a visual block editor or Markdown, revisions, trash (30 days), and approval of changes to live pages for roles that can't publish | `/admin/pages` |
| Image library: re-encoded, metadata stripped, thumbnail + large | `/admin/media` |
| Users, roles and permissions, sign in as a customer | `/admin/users`, `/admin/roles` |
| Site settings stored in the database | `/admin/settings` |
| Email templates in MJML with the site's style, a sending log, bounces and suppressions, and newsletter campaigns to saved audiences (the `email` and `newsletter` modules) | `/admin/email`, `/admin/newsletter` |
| Plugins admins install without a rebuild: signed packages with blocks, settings and sandboxed WebAssembly code (the `plugins` module) | `/admin/plugins` |
| Webhooks: signed JSON on every content change, retried, public `https://` only (the `webhooks` module) | `/admin/webhooks` |
| Analytics and marketing scripts behind a consent banner, allowed by the CSP only while active | `/admin/scripts` |
| Installable as an app, with app icons and an offline page (the `web_app` module) | `/manifest.webmanifest`, `/icons/...` |
| Generated Open Graph images | `/og/...` |
| Audit log of security events and admin changes (kept a year) | `/admin/audit` |
| Failed jobs (retry/discard) and database backups | `/admin/system` |
| Sitemap with `hreflang`, robots.txt, health check | `/sitemap.xml`, `/health` |
| Whole pages cached for visitors until the data they show changes (the `response_cache` module) | `/admin/response-cache` |
| English and Japanese site, admin, messages and email; translated pages | `resources/lang` |

Features marked as a module are optional, and so are menus, search, notifications, email templates, forms, the newsletter, comments, the contact form, plugins, analytics, the broken-link checker, redirects and the 404 log, rate limits per address, the page cache, preview links, the content calendar, feeds, fonts, image services, share images, magic links, social sign-in, the AI assistant server (MCP), importing from WordPress and Markdown, CSP reports and the examples: 52 modules in all. The repository installs them all (the `everything` preset; `npm run setup` offers smaller ones). Switch one off with its `*_ENABLED` setting (`API_ENABLED=false`, say) or remove it with `npm run module:remove <name>`. See [the modules in this repository](docs/modules.md#the-modules-in-this-repository).

Authentication events (`Login`, `Failed`, `Lockout`, `PasswordReset`, `TwoFactorEnabled`, …) live in [src/events/mod.rs](src/events/mod.rs), named after the ones proposed upstream in laravel/rust-framework#269; the audit log listens to them, and you can add your own listeners.

**Languages.** English and Japanese out of the box; offer languages with `APP_LOCALES` and pick the default (the language pages are written in) with `APP_LOCALE`. Each language has a folder in `resources/lang/<locale>/`:

| File | Holds |
| --- | --- |
| `site.json`, `admin.json` | Interface strings for each frontend, used as `t('Log in')` in Vue |
| `server.json` | Field names (`attributes`) and server messages (`messages`): validation errors, notices, toasts and email text |

Keys are the English text, so a missing translation shows English. `server.json` also holds the framework's validation templates (`"The :attribute field is required."`); [src/support/i18n.rs](src/support/i18n.rs) matches each error back to its template and fills in the translated field name. Catalogs load once at startup, so restart the server after editing them. To add a language, copy `resources/lang/ja`, translate it, add the code to `APP_LOCALES` and its name to `LANGUAGE_NAMES` in [resources/js/shared/i18n.ts](resources/js/shared/i18n.ts).

**Translated pages.** In the page editor each extra language has a tab. A translation has its own title, slug, excerpt and body and lives at `/{locale}/pages/{slug}`; publishing and the trash follow the original page.

## Coming from Nuxt

The same ideas, with Rust on the server and Inertia instead of Nuxt's router:

| Nuxt | Here |
| --- | --- |
| `pages/` and `nuxi add page` | Rust routes in [src/routes/web.rs](src/routes/web.rs); `npm run make:page -- pricing` (or `admin/reports`) scaffolds the handler, route, Vue page and test |
| `useFetch` / `useAsyncData` | The handler returns the page's props; no API layer for pages. For data that isn't a page visit, Inertia's `useHttp` with response types generated from Rust (the page editor's live preview and image picker in [MarkdownEditor.vue](modules/pages/resources/js/admin/components/MarkdownEditor.vue)) |
| `layouts/` and `definePageMeta` | Persistent layouts chosen by page name in [modules/admin/resources/js/admin/app.ts](modules/admin/resources/js/admin/app.ts); pages set their title with `<PageMeta>` and header buttons with `<PageActions>`. The sidebar, menus and toasts stay mounted between pages. The public site keeps per-page layouts so its SEO tags render on the server |
| `pageTransition` | Page content cross-fades with the View Transitions API ([resources/js/shared/transitions.ts](resources/js/shared/transitions.ts)); off for reduced motion |
| `<ClientOnly>` | [ClientOnly.vue](resources/js/shared/components/ClientOnly.vue), with `<LocalTime>` built on it to show dates and times as `<time>` elements in the visitor's time zone |
| Typed `$fetch` and route types | Props and shared props generated from Rust structs (`npm run types:generate`); `route('accounts.admin.users.edit', { user: 3 })` from the Rust router |
| `<NuxtLink>` prefetching | `<Link prefetch>` on the site; the admin prefetches any page link on hover ([resources/js/shared/prefetch.ts](resources/js/shared/prefetch.ts)) |
| SSR + hydration | Node SSR server for the public site (`INERTIA_SSR`); the admin renders in the browser |
| Route rules / ISR | The page cache, refreshed on every content change |
| `useHead` / `useSeoMeta` | `<Head>`; public pages get description, canonical, Open Graph and Twitter tags from [SeoHead.vue](resources/js/site/components/SeoHead.vue), rendered on the server |
| `@nuxtjs/color-mode` | System, light or dark, applied before first paint ([resources/js/shared/theme.ts](resources/js/shared/theme.ts)) |
| `@nuxt/image` | Media-library images in pages get `srcset`, `sizes`, dimensions and lazy loading |
| `@nuxtjs/i18n` | `resources/lang/<locale>/`, translated pages at `/{locale}/pages/{slug}`, server messages and email |
| `@nuxtjs/sitemap`, robots | `/sitemap.xml` with `hreflang`, `/robots.txt` |
| Server middleware | Rust middleware ([src/http/middleware](src/http/middleware)) |
| Nuxt DevTools | Vue DevTools while `npm run dev` runs (Alt+Shift+D) |
| `nuxt.config` runtime config | `.env` settings, typed as Rust config sections |
| Auto-imports | Nuxt UI's components and composables are auto-imported in the admin; Vue APIs and the site's components are imported explicitly, by choice |

**Types from Rust.** The data the server sends (models, page props and the shared props every page gets) is typed in Rust and generated into [resources/js/shared/generated](resources/js/shared/generated) with [ts-rs](https://github.com/Aleph-Alpha/ts-rs): a struct gets `#[derive(TS)] #[ts(export)]`, and `npm run types:generate` writes the TypeScript. [resources/js/shared/types.ts](resources/js/shared/types.ts) re-exports them, so renaming a field in Rust fails `npm run types:check` where Vue still uses the old name. Run it after changing those structs.

**Typed routes.** `npm run routes:generate` writes [resources/js/shared/routes.ts](resources/js/shared/routes.ts) from the Rust router, so `route('accounts.admin.users.edit', { user: 3 })` is checked by `npm run types:check`. Run it after changing routes.

**Server-side rendering.** With `INERTIA_SSR=true`, public site pages arrive as finished HTML (good for search engines and the first paint), then Vue takes over in the browser. The admin panel always renders in the browser. Locally the Vite dev server renders them; in production `npm run build:ssr` builds `bootstrap/ssr/ssr.js`, which carries its own dependencies, and `npm run ssr` serves it on port 13714. In Docker it's the `ssr` container, reached through `SSR_URL`. If the SSR server is down, pages fall back to rendering in the browser.

**Examples.** With `EXAMPLES_ENABLED=true` (the local default in `.env.example`; off unless set), every feature above has a small working page to read and copy, each listing the files it's made of. In the admin, under **Examples** (`/admin/examples`): live props, realtime events with `to_others()` and connection status, a staff chat room (history, live messages, who's online, and "is typing…" sent browser to browser as whispers), presence, forms with live validation, typed `useHttp` requests, and the interface building blocks (`PageMeta`/`PageActions`, `ClientOnly`, `LocalTime`, translations, typed routes). On the site, `/examples`: server rendering and hydration, SEO tags, prefetching links, Markdown with responsive images, color mode and a public realtime channel fed from the admin. They're a [module](docs/modules.md) in [modules/examples](modules/examples): `npm run module:remove examples` takes them out.

**Live updates (WebSockets).** Pages update while they're open, through Laravel Echo and a Reverb server. The admin's overview and pages list refresh when anyone changes content, and the page editor shows who else has the page open and warns when one of them saves. Browsers get the server's address and public key in the shared `realtime` prop, so one build runs anywhere; with `BROADCAST_CONNECTION=log` (the local default) it's `null` and pages simply aren't live. Locally, set `BROADCAST_CONNECTION=reverb` and the three `REVERB_APP_*` values, then run `npm run dev:reverb` next to `npm run dev`. Adding your own takes three steps, and the third is optional:

1. **Event.** A struct in [src/events/mod.rs](src/events/mod.rs) with `#[derive(Event)] #[event(broadcast(private = "orders.{order_id}"))]`, dispatched from the handler. Only `pub` fields are sent, and every subscriber gets the same payload.
2. **Channel.** Who may listen, in [src/routes/channels.rs](src/routes/channels.rs): `channel.private("orders.{order}", ...)` returning `true`/`false`, or `channel.presence(...)` returning the member's public details.
3. **UI.** Either no frontend code at all, by making a prop live: `orders => inertia::lazy(load).live(inertia::on(&OrderUpdated { .. })?)` reloads just that prop when the event fires (see the dashboard and pages list). Or, from [resources/js/shared/realtime.ts](resources/js/shared/realtime.ts): `useRealtime('orders.5', 'OrderUpdated', (event) => ...)`, `usePublicRealtime(...)`, `usePresence('pages.5', userId, { PageSaved: ... })` for a reactive member list ([EditorPresence.vue](modules/pages/resources/js/admin/components/EditorPresence.vue)), or `useConnectionStatus()`.

Events that update open screens are declared with `immediately` (`#[event(broadcast(private = "staff", immediately))]`): a queued broadcast waits for the worker's next poll, which took over 2 seconds in testing, while an immediate one reaches other browsers in milliseconds. Leave the queue for broadcasts that may wait. Dispatch with `laravel::broadcast::event(e).to_others()` to skip the tab that made the change; Inertia sends its socket ID with every request. Test broadcasts with `broadcast::fake()` and channel rules with `POST /broadcasting/auth` ([tests/kernel/realtime.rs](tests/kernel/realtime.rs)).

**Page cache.** The public site caches what it builds from content: the home page list (per language), each live page's rendered Markdown and language links, and the sitemap ([src/support/content_cache.rs](src/support/content_cache.rs)). Every key includes a content version that any write to a page or translation bumps, so changes show on the next request. Drafts previewed by staff are never cached. Use a shared `CACHE_STORE` (`database` or `redis`) when you run more than one site container.

| Setting | Default | Effect |
| --- | --- | --- |
| `APP_ROLE` | `site` | `site` or `admin`, which service this process is (tests use `all`) |
| `SITE_URL` / `ADMIN_URL` | – | Base URLs each service uses to link to the other |
| `REGISTRATION_ENABLED` | `true` | `false` turns off public sign-up (admins can still create users) |
| `REQUIRE_STAFF_2FA` | `true` | Editors and admins must confirm 2FA before they can open `/admin` |
| `APP_LOCALE` / `APP_LOCALES` | `en` / `en,ja` | Default language and the languages the site offers |
| `INERTIA_SSR` / `SSR_URL` | `false` / – | Server-render public pages; where the SSR server listens when it isn't on the same machine |
| `TRUSTED_PROXIES` | – | Load balancer IPs/CIDRs (or `*`) whose `X-Forwarded-*` headers are believed; set it behind any proxy |
| `HEALTH_TOKEN` | – | Bearer token for `/health`; unset, the endpoint returns `404` |
| `BACKUP_DISK` / `BACKUP_BUCKET` / `BACKUP_KEEP` | `local` / – / `14` | Where backups are stored (`backups` = the private `BACKUP_BUCKET` on the `AWS_*` account, off the server); how many to keep |
| `MEDIA_DISK` / `MEDIA_URL` / `ASSET_URL` | `public` / – / – | Upload storage, and CDN addresses for media and built assets (see [Deploying anywhere](#deploying-anywhere)) |

Page bodies are Markdown, rendered and sanitized on the server ([modules/pages/src/support/markdown.rs](modules/pages/src/support/markdown.rs)) and styled with Tailwind's `prose` classes. The site's components come from the UI kit chosen at setup (`npm run ui:set <kit>`, see [docs/features/ui-kits.md](docs/features/ui-kits.md)); with shadcn-vue, `npm run shadcn -- add <component>` adds more.

## Tests

```sh
cargo test                          # all business-rule tests
cargo test --target-dir target/test # on Windows while `npm run dev` is running (it locks the main .exe)
npm run test:e2e                    # browser tests (Playwright) on the production build: see docs/testing.md
```

## Two-factor authentication

TOTP (RFC 6238, works with any authenticator app) with 8 single-use recovery codes. Codes are single-use even inside their 30-second window, challenges expire after 5 minutes and lock after 5 wrong codes, and secrets and recovery codes are encrypted at rest with `APP_KEY`. Users manage it at `/settings/two-factor`; an admin can reset another user's 2FA from the user's edit page.

## Validation: one source of truth

Every form's rules live only in its Rust `#[laravel::input]` struct. The admin forms validate live as you leave each field through a port of [Laravel Precognition](https://laravel.com/docs/precognition) in [src/http/precognition.rs](src/http/precognition.rs):

- In the handler, take `Form<T>` instead of `Valid<T>`. It validates and authorizes the same way, and returns `204` before the handler body runs when the request is a Precognition check.
- On the route, add `.middleware(precognitive)`. It marks the response for the client and returns only the errors for the fields being checked.
- In Vue, use `useForm(method, url, data)`, call `form.validate('field')` on blur, and `form.submit()` to save.

Only routes whose handler takes `Form<T>` should get the middleware: a `Valid<T>` handler has no early exit, so a Precognition request would save.

## Security defaults

- Bcrypt passwords; 12+ characters with mixed case and a number; login throttled per email+IP, plus route throttles on register/reset.
- Session regenerated on login; changing a password signs out other devices; suspended users are signed out on their next request.
- CSRF protection, encrypted session (`SESSION_ENCRYPT=true`) and HttpOnly cookies; set `APP_URL` to `https://…` in production so cookies get `Secure` and HSTS is sent.
- Optional TOTP 2FA for everyone, required for staff by default (see above).
- Every admin action is authorized on the server (role middleware + policies). Fill structs block mass assignment, so `role` can't be submitted on sign-up.
- CSP with per-request script nonces outside debug mode, plus `X-Frame-Options: DENY`, `Referrer-Policy`, `Permissions-Policy` and COOP. The site also allows no inline styles; the admin allows them because Nuxt UI needs them. Nuxt UI icons are bundled at build time, so nothing is fetched from third parties.
- The admin service has no public pages and the site service has no admin routes (`404`). Put the admin hostname behind a VPN or IP allowlist if you can.
- Page bodies are Markdown, sanitized on the server with an allowlist (`ammonia`) before they reach `v-html`.

## Production checklist

`APP_ENV=production`, `APP_DEBUG=false`, an HTTPS `APP_URL` per service, separate `SESSION_COOKIE` names, `npm run build` then `cargo run --release` (or the Docker image), a running queue worker (password reset mail is queued) and scheduler (pruning and backups), a real `MAIL_MAILER`, `TRUSTED_PROXIES` if you're behind a load balancer (otherwise every visitor shares the proxy's IP for rate limits and the audit log), a `HEALTH_TOKEN` for your monitor, `BACKUP_DISK` pointing somewhere off the server with its `BACKUP_ENCRYPTION_KEY` kept elsewhere too, a restore you have practised ([Operations](docs/operations.md#practising-a-restore)), staff 2FA left on, only the modules you use, and no startup warnings in the logs (see [Deploying anywhere](#deploying-anywhere) and the [full checklist](docs/deployment.md#production-checklist)).

---

## Built on Laravel for Rust

Crustalis runs on [Laravel for Rust](https://laravel.com/rust/docs): routing, Inertia, validation, the ORM and migrations, queues, workflows and broadcasting come from the framework. Its [documentation](https://laravel.com/rust/docs) covers those; this repository's [docs](docs/README.md) cover the CMS.

## Security vulnerabilities

Please report vulnerabilities privately through [a security advisory](https://github.com/Trinity-GK/crustalis/security/advisories/new) rather than a public issue. [SECURITY.md](SECURITY.md) says what to include, which versions get fixes and what happens next. [Users and security](docs/users-and-security.md) describes how the CMS protects sites.

## License

Crustalis is released under the [MIT License](LICENSE). Copyright © 2026 Trinity G.K. Third-party components, including Laravel for Rust (MIT) and the packages in `Cargo.lock` and `package-lock.json`, keep their own licences.
