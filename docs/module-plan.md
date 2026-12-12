# The module plan (Nuxt-style add-ons)

This is the plan that took the CMS to 1.0, kept for its design notes; nearly all of it is done. What comes next is in the [roadmap](roadmap.md).

Nuxt grows through modules: one line in `nuxt.config` adds icons (`@nuxt/icon`), fonts (`@nuxt/fonts`), images (`@nuxt/image`), SEO and more. This plan gives the CMS the same: an add-on is installed with one command, contributes to both the Rust server and the Vue frontends, and needs no hand edits elsewhere.

## Where we start from

Already built in, but hard-wired rather than modular:

| Nuxt module | Here today | Gap |
| --- | --- | --- |
| `@nuxt/icon` | Nuxt UI icons in the admin, bundled at build time; Lucide components on the site | Two icon systems, no shared `<Icon>` |
| `@nuxt/fonts` | Done: self-hosted at build time via `laravel-vite-plugin`, metric fallbacks, preloads, font choice in Settings | Not yet a removable module |
| `@nuxt/image` | `srcset`/`sizes`/lazy for media-library images in Markdown; three fixed sizes at upload | No `<Image>` component, no on-demand sizes, no AVIF, no image CDN providers |
| `@nuxtjs/seo` | Sitemap, robots, server titles and descriptions, JSON-LD, `SeoHead.vue`, slug redirects | No OG images |
| `@nuxtjs/i18n` | Built in | Not a module (fine to keep in core) |
| `@nuxtjs/color-mode` | Built in | Not a module (fine to keep in core) |

## Design: what a module is

Rust has no runtime plugin loading, so a module is compiled in. It is a **Cargo crate plus an npm package**, connected by a manifest.

```
cms-icons/
├── Cargo.toml            # crate: cms-icons
├── src/lib.rs            # a laravel-rust ServiceProvider + config section
├── package.json          # npm: @cms/icons
├── vite.ts               # Vite plugin (build-time work)
├── runtime/              # Vue components and composables for site and/or admin
└── cms-module.json       # name, version, compatible CMS range, what it contributes
```

The **Rust side** is a framework [service provider](https://laravel.com/rust/docs/packages), which can already add routes, middleware, `<head>` tags, migrations, commands, scheduled tasks, config sections and embedded assets.

**CMS hooks** the core must add, because providers don't cover them yet:

| Hook | Why |
| --- | --- |
| CSP contributions (`img-src`, `font-src`, `connect-src`, `script-src` hashes) | Modules must not weaken the policy by hand; core merges declared origins, as it does for `MEDIA_URL` today |
| Permissions | A module registers its own (`forms.manage`), shown in the roles editor |
| Admin navigation and settings panels | Sidebar entries and a settings tab per module |
| Shared props | Namespaced (`modules.icons`), never top-level, to avoid the prop-shadowing bug we hit with `links` |
| Translations | Each module ships `lang/<locale>/*.json`, merged into the catalogs and covered by `translations:check` |
| Content hooks | Markdown extensions, page fields, `ContentChanged` listeners |
| Startup checks | Add warnings to `deployment_checks` |

**The frontend side** is a Vite plugin (build-time work: scanning, downloading, generating) plus a Vue plugin that each app installs. One `modules` list drives both bundles, each module declaring `site`, `admin` or both, so the site stays lean.

**Installing:** `npm run module:add icons`, which:

1. Adds the crate and npm package.
2. Registers the provider in `src/app.rs` and the Vite plugin in `vite.config.ts`.
3. Appends documented settings to `.env.example`.
4. Runs `types:generate` and `routes:generate`.

`module:remove` reverses it. Migrations are forward-only, so removing a module that has tables leaves them, and says so.

## Phase 0: the module system

**Status: done for in-repo modules** (see [Modules](modules.md)). Each module is a crate in `modules/<name>/` (`cms-module-<name>`) that depends on the kernel crate, compiled into the site (see Phase A below). Module permissions, settings panels, startup checks and test helpers are in too, so every item below is done.

1. Write the `cms-module.json` schema and version compatibility checks (fail the build on an incompatible module).
2. Add the core hooks above: CSP, permissions, admin nav, settings panels, namespaced props, translations.
3. Make the Vite and Vue plugin loaders read one module list.
4. Write the `module:add` / `module:remove` / `module:list` scripts.
5. Move one existing feature out of core into a module as the proof (the examples are a good first candidate: self-contained and optional).
6. Add test helpers so a module tests its routes, props and CSP in isolation.

**Done when:** the examples ship as a module that installs and removes cleanly with CI green both ways.

## Phase 1: icons, fonts, images

### Icons (`cms-icons`, like `@nuxt/icon`)

**Status: shipped in core** (see [Frontend → Icons](frontend.md#icons)), including the icon picker, used by menu links. What remains is moving it into a module. The original plan, for reference:

- One `<Icon name="lucide:home" />` for both bundles, from any Iconify set.
- **Build-time bundling** of only the icons used: scan templates, plus a safelist for icons named in data such as page content or settings. Nothing is fetched from an icon API at runtime, so the CSP stays `'self'`.
- Server-rendered on the site (inline SVG, no layout shift); `currentColor` and size props.
- Custom SVG folders as a set (`cms:logo`), so brand icons work the same way.
- An icon picker component for admin forms (menu builders, settings).
- Replaces the site's direct Lucide imports; Nuxt UI keeps its own `UIcon` but reads the same bundle.

**Done when:** a site page and an admin page show the same icon from one source, the SSR HTML contains the SVG, and CI fails on a missing icon name.

### Fonts (`cms-fonts`, like `@nuxt/fonts`)

**Status: shipped in core** (see [Frontend → Fonts](frontend.md#fonts)), built on `laravel-vite-plugin`'s own font support. What remains is moving it into a module once Phase 0 exists. The original plan, for reference:

- Declare families in config: provider (Google, Bunny, Fontsource, local files), weights, styles and subsets.
- **Download at build time and self-host** under `public/build/fonts`, hashed and cached for a year. No requests to Google at runtime, which helps privacy (GDPR) and keeps CSP `font-src 'self'` (or `ASSET_URL`).
- Generate `@font-face` with `font-display: swap`, and preload the primary weights through `head()`.
- Fallback metrics (size-adjust) to cut layout shift.
- Wire into Tailwind theme variables for the site, and Nuxt UI's font variable for the admin.
- An admin setting to choose the site's heading and body fonts from the configured families.

**Done when:** the site uses a Google font with zero third-party requests, Lighthouse shows no font-related layout shift, and the CSP is unchanged.

### Images (`cms-images`, like `@nuxt/image`)

**Status: mostly shipped in core** (see [Content → Image providers](content.md#image-providers)): `<Image>`, on-demand sizes as lossy WebP, AVIF or both (`IMAGE_FORMATS`), Markdown images, blurred placeholders, focal points and crops, named presets, and the `local` provider, with `imgproxy`, `cloudflare`, `imgix` and `bunny` in the image_providers module. The original plan, for reference:

- An `<Image>` / `<Picture>` component for both bundles: `src`, `width`, `height`, `sizes`, `format`, `quality`, `fit`, `loading`, `placeholder`.
- **Providers:**
  - Local: an `/_img` endpoint that resizes on demand. URLs are signed so it can't be abused, and results go to a cache disk (local or S3).
  - Image CDNs: Cloudflare Images, imgproxy, imgix, Bunny Optimizer.
  - Choose per environment (`IMAGE_PROVIDER`).
- AVIF and WebP with fallback, chosen per browser through `<picture>`.
- Blurhash or low-quality placeholders stored with each media item at upload.
- Focal point editing in the media library, used by `fit=cover` crops.
- Upgrade the existing Markdown `srcset` logic (`responsive_images.rs`) to use the provider, so page bodies benefit without changes.
- Presets (`thumbnail`, `hero`, `og`) defined once in config.

**Done when:** a 4000 px upload is served as a sized AVIF to the browser, the signed URL can't be altered, and existing pages get smaller images with no content edits.

## Phase 2: more modules

Order chosen by how often a CMS needs them:

| Module | Like | Scope | Status |
| --- | --- | --- | --- |
| `cms-seo` | `@nuxtjs/seo` | OG image generation and per-page SEO fields (server titles, slug redirects and JSON-LD are already in core) | OG images and per-page SEO fields (search title, description, share image, noindex) in core |
| `cms-forms` | Nuxt form modules | Form builder in the admin, submissions inbox, email notifications, spam protection with the existing honeypot | Done: the `forms` module (Admin → Forms, `form` block, submissions in the inbox, notification emails) |
| `cms-newsletter` | Newsletter modules | Double opt-in sign-up, tags, campaigns in Markdown on email templates sent to an audience in batches by the queue, now or later, CSV import and export, tracking counts only by default | Done: the `newsletter` module (Admin → Newsletter, `newsletter` block) |
| `cms-comments` | Comment modules | Comments on posts with replies, guests or signed-in people, a moderation queue, spam checks and live updates | Done: the `comments` module (Admin → Comments, a section under posts and pages) |
| `cms-search` | `@nuxt/content` search | `/search` per language on the framework's search; typo tolerance by switching `SEARCH_ENGINE` | In core |
| `cms-blocks` | `@nuxt/content` components | Structured page blocks (hero, gallery, CTA) alongside Markdown, with live preview | In core |
| `cms-scripts` | `@nuxt/scripts` | Third-party scripts (analytics, embeds) with consent | In core |
| `cms-consent` | Cookie consent modules | Consent banner and record, gating `cms-scripts` | In core |
| `cms-analytics` | Plausible/Umami modules | Privacy-friendly, self-hosted page views in the overview | Done: the `analytics` module (a "Site visits" card on the overview) |
| `cms-feeds` | `@nuxtjs/feed` | RSS/Atom for pages | Done: the `feeds` module (Atom) |
| `cms-pwa` | `@vite-pwa/nuxt` | Manifest, offline page, app icons | Done: the `web_app` module |
| `cms-social-login` | `nuxt-auth-utils` | Google/GitHub sign-in through the framework's social login | In core |

Features "in core" can move into modules later; that is packaging, not missing functionality.

## Kernel and modules: everything optional

The goal, as in Nuxt: a kernel with nothing but the framework layer, and every feature (the admin UI included) a module chosen with the command line when a site is set up, and added or removed later.

- **Kernel** (`cms-kernel`): boot, the module registry and its hooks, the migrations runner, the settings store, the site/admin service split, security headers and CSP, i18n, Inertia and Vite wiring, health, and site scoping (an isolation guarantee, so not optional). No users, pages or screens.
- **Modules**, each a crate plus its frontend: `auth` (users, sessions, 2FA, passkeys, roles), `admin` (the Nuxt UI shell, navigation and dashboard that other modules plug their screens into; without it the admin service doesn't start), `pages`, `media`, `site` (the default theme), and the rest: menus, SEO, search, feeds and content checks. Forms, newsletter, comments, analytics, redirects, link checker, import, calendar, previews, CSP reports and the others in [Modules](modules.md#the-modules-in-this-repository) are modules already.
- **Manifests** gain `requires`, `optional` and `conflicts`; the CLI resolves them and migrations run in dependency order.
- **CLI:** `npx github:michael-trinity/create-cms` asks for a preset (kernel only, headless, blog, marketing site, everything) and modules; `module:add` / `module:remove` (`--purge`, with a backup, to drop tables) afterwards. Adding a module rebuilds the site, as in Nuxt.

**Phase A (done):** the repository is a Cargo workspace. The kernel is the crate `cms-kernel` (its code still in `src/`), each module is a crate (`cms-module-<name>`), and the site (`app/`) hands the kernel its modules at startup, so modules no longer have to be compiled inside the kernel.

**Phase B:** move features out of the kernel into first-party modules, one PR each. CSP reports went first (`modules/csp_reports`) and set the pattern: `git mv` the feature's model, handlers, migration (same file name, so sites that ran it don't run it again), pages and tests into the module; its permission keeps its key as a `Permission::Module`; it schedules its own commands with the kernel's `ScheduleConfig` times; it gets a sidebar entry from `nav.ts`; and where the kernel still needs it, a `Module` hook takes the place of the import (here `csp_reports()`, the report endpoint). Then `npm run module:remove` must leave the kernel building and its tests green. Analytics followed (`modules/analytics`), adding the `web_middleware()` and `dashboard()` hooks and moving its site setting into the module's settings with a data migration. Then the link checker (`modules/link_checker`), whose overview warning became a `dashboard()` card, and redirects with the 404 log (`modules/redirects`), whose 404 handling runs as the module's `web_middleware()`, and the importer (`modules/import`), whose permission became `import.content` (module permissions start with the module's name; a migration renamed it in every role), and the content calendar (`modules/calendar`), which has no permission of its own, and preview links (`modules/previews`), which added the `editor_panel()` hook, and the contact form (`modules/contact`, now required by `forms`), whose messages reach the data export and account deletion through `personal_data()` and `forget()`, and webhooks (`modules/webhooks`), which listen to page events themselves; scheduled publishing now sends a `PageWentLive` event, and the SSRF guard stayed in the kernel as `support::public_urls`; and the installable web app (`modules/web_app`), which added the `head()` hook for its manifest tags; and the headless API (`modules/api`), which added `api_routes()`, the site's settings navigation for modules, and the `PasswordChanged` event its tokens are revoked on; and the feeds (`modules/feeds`), the first provisional feature to move in a 1.x release, whose head link is a `head()` tag and whose tag pages link their feed through the module's site props. Next, in 1.x minor releases: the provisional features listed in [module-api.md](module-api.md#provisional), each installed by default when it moves. Pages, media, accounts and the admin shell stay in the kernel until a major version (see the scope of 1.0 below). Migrations keep their file names, so sites that already ran them don't run them again.

**Phase C:** the interactive installer and presets; CI builds the kernel alone and every preset. Done so far: `npm run setup` asks for a preset (`minimal`, `blog`, `site`, `everything`) and sets the site up; `module:preset` switches presets; manifests declare `requires` and `conflicts`, which the CLI and both builds enforce; CI sets up and tests `minimal`, `blog` and `site`. A new site starts with [create-cms](https://github.com/michael-trinity/create-cms) (`npx github:michael-trinity/create-cms my-site`), which asks the same questions, and `npm run cms:update` takes in later releases.

**Version 1 is ready when:**

1. The kernel alone builds, boots (`doctor` passes, `/up` answers) and passes its tests with an empty `cms.modules.json`, and CI runs that build next to the full one on every pull request.
2. Every optional feature that other code doesn't build on is a module, and the rest is listed as provisional in [module-api.md](module-api.md). Manifests declare `requires` and `conflicts`; `module:add` adds what a module requires, and `module:remove` refuses while an installed module still needs it.
3. A new site starts from a preset with one command (`minimal`, `blog`, `site`, `everything`), and CI builds and tests each preset.
4. An existing 0.x site upgrades in place and keeps its data, role grants and settings: migrations and permission keys keep their names, and a setting that moved gets a data migration.
5. The module API (the `Module` trait and its hooks, and the frontend files a module may provide) is documented as stable, with a guide to writing a module. Breaking it after 1.0 needs a major version.
6. Docs and CHANGELOG are complete and the version is `1.0.0`. Tagging the release is the maintainer's call.

**Scope of 1.0.** Pages, media, users, roles, sites and the admin shell stay in the kernel through 1.x. Every module builds on them, so moving them would break every module and needs a major version. The optional features still in the kernel are listed as provisional in [module-api.md](module-api.md#provisional); they can become modules in minor releases, installed by default, as the 0.x extractions did. Criteria 2 to 6 are met; criterion 1 is met locally (the kernel alone builds and passes its tests, and `doctor` and `/up` have their own tests), and its CI job is ready but hasn't run while GitHub Actions is unavailable for the repository.

## Phase 3: ecosystem

- A module registry: done as `modules.registry.json`, with modules fetched from their own repositories by `npm run module:add github:owner/repo` (see [Modules](modules.md#modules-from-other-repositories)). The "Modules" admin page listing what's installed is done too (Admin → Modules).
- Starter template: done as `npm run make:module -- my-module`, which scaffolds the crate, manifest, pages, translations and tests and installs it (see [Modules](modules.md)).
- Compatibility CI: each official module is tested against CMS releases.
- Docs per module, generated from its manifest and config section.

## Principles

- **Secure by default:** a module declares every origin it needs, and core keeps the CSP strict. Nothing fetches third-party code at runtime unless the user opts in.
- **Build time over runtime:** download, scan and generate during the build, as `@nuxt/icon` and `@nuxt/fonts` do.
- **Both services, on purpose:** each module says whether it serves the site, the admin or both, so neither bundle carries the other's weight.
- **Typed end to end:** module config is a Rust config section, and its props and routes go through `types:generate` and `routes:generate`.
- **Removable:** `module:remove` leaves the app building and the tests green.
