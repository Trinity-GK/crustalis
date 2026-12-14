# Feature parity: Nuxt and Loco.rs

What this base offers compared with [Nuxt](https://nuxt.com) (the frontend side) and [Loco](https://loco.rs) (the Rust "Rails" side), and what's still missing. ✅ done · 🟡 partial · ⬜ not yet.

## Nuxt

| Nuxt | Here | Status |
| --- | --- | --- |
| File-based pages, `nuxi add page` | Rust routes + `npm run make:page`; `npm run make:resource` for a full CRUD resource | ✅ |
| Layouts, `definePageMeta` | Persistent admin layouts, `<PageMeta>`, `<PageActions>` | ✅ |
| Route middleware | Rust middleware (auth, permissions, 2FA, sudo mode) | ✅ |
| `useFetch` / `useAsyncData` / `$fetch` | Handler props; `useHttp` with types from Rust | ✅ |
| `useState`, `useCookie`, `useRuntimeConfig`, `app.config` | Shared props from the server; settings in the database; `.env` typed config | ✅ |
| `useHead`, `useSeoMeta` | `head::merge` on the server (`seo::describe`), `<SeoHead>` | ✅ |
| Error page, `createError` | `Error.vue` per bundle, `laravel::abort!` | ✅ |
| Loading indicator, page transitions | Inertia progress bar, View Transitions | ✅ |
| `<ClientOnly>`, `<NuxtLink prefetch>` | `<ClientOnly>`, `<LocalTime>`, `<Link prefetch>`, hover prefetch | ✅ |
| SSR + hydration | Node SSR for the site, admin client-side | ✅ |
| Route rules: ISR / SWR / cache | Content cache invalidated on change; immutable asset caching | ✅ |
| Prerender / SSG | Server-rendered on demand plus cache instead | 🟡 by design |
| Server routes (Nitro) | Rust handlers, JSON endpoints, token API | ✅ |
| Typed routes | `route()` generated from the Rust router | ✅ |
| Auto-imports | Nuxt UI components in the admin; explicit imports elsewhere | 🟡 by choice |
| DevTools | Vue DevTools in dev | ✅ |
| `@nuxtjs/i18n` | Languages, translated pages, server messages | ✅ |
| `@nuxtjs/color-mode` | System / light / dark, no flash | ✅ |
| `@nuxt/fonts` | Self-hosted at build time, choice in Settings | ✅ |
| `@nuxt/icon` | One `<Icon>` for both bundles, bundled at build time; custom SVG set; icon picker for content | ✅ |
| `@nuxt/image` | `<Image>` and Markdown images: on-demand sizes, WebP or AVIF (`IMAGE_FORMATS`); local, imgproxy, Cloudflare, imgix or Bunny Optimizer provider | ✅ |
| `@nuxtjs/sitemap`, `robots` | `/sitemap.xml` with `hreflang` from every module's public pages, chosen by staff; `/robots.txt` | ✅ |
| `nuxt-schema-org` | JSON-LD: WebSite, Organization, Article, breadcrumbs | ✅ |
| `nuxt-og-image` | A generated preview image per page (`/og/…`) | ✅ |
| `@nuxt/content` | Pages in Markdown with blocks (hero, CTA, gallery), revisions, approvals, tags, feeds; site search | ✅ |
| `@nuxt/scripts` + consent | Third-party scripts gated by a consent banner, with consent records | ✅ |
| `@nuxtjs/pwa` | Manifest, app icons, service worker with an offline page | ✅ |
| `nuxt-auth-utils` | Sessions, 2FA, passkeys, social login, API tokens | ✅ |
| `nuxt-security` | CSP with nonces, headers, rate limits, CSRF | ✅ |
| WebSockets | Reverb + Echo, live props, presence, whispers | ✅ |
| Forms | Precognition live validation; contact forms with an inbox | ✅ |
| Modules / layers | In-repo modules listed in `cms.modules.json` ([modules.md](modules.md)) | ✅ including module permissions and settings panels |

## Loco.rs

| Loco | Here | Status |
| --- | --- | --- |
| Generators: model, migration, controller, scaffold | `npm run make:model`, `make:migration`, `make:page`, `make:resource` (model + migration + admin CRUD + test), `make:module`; all with `--dry-run` | ✅ |
| Tasks (`cargo loco task`) | Console commands (`src/console`) | ✅ |
| Workers (background jobs) | Queue on database or Redis, failed-job admin | ✅ |
| Scheduler | `SCHEDULE_*` cron settings, one runner per task | ✅ |
| Mailers with templates | Framework mail, plus the email module: MJML templates in the site's style with versions, a sending log, bounces and suppressions, and restyled account emails | ✅ |
| Storage (local / S3, mirror) | Local or any S3-compatible disk for media and backups | ✅ |
| Cache | Database, Redis or memory | ✅ |
| Auth: sessions, JWT/API keys, verify, reset, magic link | Sessions, 2FA, passkeys, personal API tokens, verification, reset, email sign-in links | ✅ |
| Initializers | `booted` hooks, service providers | ✅ |
| Config per environment | `.env` + typed config sections, startup warnings | ✅ |
| `cargo loco doctor` | `doctor` command | ✅ |
| `cargo loco routes` | `route:list` (framework) | ✅ |
| Seeds / fixtures | Seeders, `db:seed demo` | ✅ |
| Request and snapshot tests | HTTP feature tests with fakes; business rules tied to tests | ✅ |
| OpenAPI (Swagger / Scalar) | `/api/openapi.json` + docs page | ✅ |
| Health / ping | `/up`, `/health` with token | ✅ |
| Deployment generators | Dockerfile, Compose, platform guide | ✅ |
| Channels (WebSockets) | Reverb | ✅ |
| Multi-tenancy | Several sites on one database, each by host name with its own content ([multi-site](multi-site.md)); a database per tenant isn't planned | 🟡 |

See [roadmap.md](roadmap.md) for the ⬜ and 🟡 items.
