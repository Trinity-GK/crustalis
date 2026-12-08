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
| `@nuxt/icon` | Nuxt UI icons (admin), Lucide components (site) | 🟡 one `<Icon>` for both: [roadmap](roadmap.md) |
| `@nuxt/image` | Responsive media-library images in Markdown | 🟡 `<Image>` with on-demand sizes: roadmap |
| `@nuxtjs/sitemap`, `robots` | `/sitemap.xml` with `hreflang`, `/robots.txt` | ✅ |
| `nuxt-schema-org` | JSON-LD: WebSite, Organization, Article, breadcrumbs | ✅ |
| `nuxt-og-image` | | ⬜ roadmap |
| `@nuxt/content` | Pages in Markdown, revisions, approvals; site search | 🟡 page blocks: roadmap |
| `@nuxt/scripts` + consent | | ⬜ roadmap |
| `@nuxtjs/pwa` | | ⬜ roadmap |
| `nuxt-auth-utils` | Sessions, 2FA, API tokens | 🟡 social login: roadmap |
| `nuxt-security` | CSP with nonces, headers, rate limits, CSRF | ✅ |
| WebSockets | Reverb + Echo, live props, presence, whispers | ✅ |
| Forms | Precognition live validation; contact forms with an inbox | ✅ |
| Modules / layers | Built-in features; module system planned | ⬜ [roadmap](roadmap.md) Phase 0 |

## Loco.rs

| Loco | Here | Status |
| --- | --- | --- |
| Generators: model, migration, controller, scaffold | `make:migration` (framework), `npm run make:page`, `npm run make:resource` (model + migration + admin CRUD + test) | ✅ |
| Tasks (`cargo loco task`) | Console commands (`src/console`) | ✅ |
| Workers (background jobs) | Queue on database or Redis, failed-job admin | ✅ |
| Scheduler | `SCHEDULE_*` cron settings, one runner per task | ✅ |
| Mailers with templates | Framework mail, localized password reset | ✅ |
| Storage (local / S3, mirror) | Local or any S3-compatible disk for media and backups | ✅ |
| Cache | Database, Redis or memory | ✅ |
| Auth: sessions, JWT/API keys, verify, reset, magic link | Sessions, 2FA, personal API tokens, reset | 🟡 magic link: roadmap |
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
| Multi-tenancy | | ⬜ not planned |

See [roadmap.md](roadmap.md) for the ⬜ and 🟡 items.
