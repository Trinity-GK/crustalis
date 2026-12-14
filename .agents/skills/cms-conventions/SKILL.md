---
name: cms-conventions
description: How Crustalis, this CMS, is put together and the rules every change must follow. Load first for any change in this repository (Rust or Vue), before the framework skills: the site/admin split, where code goes, the Vue frontend (not React), generated types and routes, translations, and the pitfalls that broke builds before.
---

# Crustalis conventions

This app is Laravel for Rust + Inertia v3 + **Vue 3** (not React: ignore React examples in the framework docs and `inertia-frontend` skill; use the Vue equivalents). Read `docs/README.md` for the full guides.

## Two services, one binary

`APP_ROLE` = `site` (public pages, `resources/js/site`, Tailwind + the UI kit in `cms.ui.json` (shadcn-vue by default, docs/features/ui-kits.md), server-rendered) or `admin` (`/admin`, the admin module's `modules/admin/resources/js/admin`, Nuxt UI, browser-only; `@/admin/…` resolves there, and `resources/js/admin/` keeps only the site's own staff pages and `nav.ts`). Tests use `all`.

- Public routes go in `site()` in `src/routes/web.rs`; staff routes in `admin()` (already behind `Authenticate`, `require_permission(Permission::AdminAccess)`, `require_staff_two_factor`).
- Never import site code into the admin bundle or the reverse; shared code lives in `resources/js/shared`.
- The site's CSP allows no inline styles. New external origins (CDN, APIs) must be added in `security_headers` (`src/http/middleware/mod.rs`) from config, never hard-coded.

## Where things go

| Change | Place |
| --- | --- |
| Handler | `src/http/handlers/<resource>.rs` or `admin/<resource>.rs`; CRUD verbs only, sub-resource modules for other actions |
| Model, policy, factory | One file in `src/models/` |
| Permission | `Permission` enum in `src/models/`, plus the roles editor picks it up |
| Domain helper | `src/support/<topic>.rs` |
| Event / listener | `src/events/mod.rs`, `src/listeners/mod.rs`; a module's in its `listeners.rs` (grouped, not one file each) |
| Config | Field on `Cms` (`src/config/cms.rs`) or a small `Section` struct; document it in `.env.example` and `docs/configuration.md` |
| Vue page | `resources/js/<site|admin>/pages/...`, named by the component string the handler renders |

Start new code from a generator (`npm run make` lists them; see `cms-generators`): `make:page`, `make:resource`, `make:model`, `make:migration`, `make:module`. Each writes working, tested code and takes `--dry-run`.

## Types and routes come from Rust

- Any struct sent to the browser: `#[derive(Serialize, TS)] #[ts(export)]`, usually `#[serde(rename_all = "camelCase")]`. Run `npm run types:generate`; import from `@/shared/types`.
- After any route change run `npm run routes:generate`; link with `route('accounts.admin.users.edit', { user: id })` from `@/shared/routes`, never hand-written URLs in new code.
- CI fails if either generated file is stale. Commit them.

## Strings and languages

- Every UI string in Vue goes through `t('English text')` (`useI18n` from `@/shared/i18n`) and needs a Japanese entry in `resources/lang/ja/site.json` or `admin.json`.
- Server text (flash toasts, validation, emails, audit log descriptions) is English in Rust; add the Japanese to `resources/lang/ja/server.json` (`messages`, and `attributes` for new field names).
- `npm run translations:check` must pass.

## Pitfalls that bit us

- **Shared props shadow:** a page prop named like a shared one (`links`, `auth`, `site`, `locale`, `messages`, `realtime`, `modules`) silently replaces it. Pick another name.
- **SEO titles:** set `<title>` and description on the server with `seo::describe(title, description)` in the handler; Vue `<Head>` alone is invisible to crawlers.
- **Slugs:** renames are redirected automatically (`PageRedirect`, recorded by a model listener). Don't add slug-handling to individual handlers.
- **SSR safety:** no `window`/`document` in site templates or setup; use `onMounted` or `<ClientOnly>`. Show every date and time with `<LocalTime :value>` (a `<time datetime>` element; `utc` for dates without a time of day and for text that mustn't change after the server renders it), never as bare text, which also avoids hydration mismatches. Inside a sentence, `<Placeholders :text="t('Last used :date')">` with a `#date` slot. `formatDate` is for strings only (attributes, tooltips).
- **Tests and `.env`:** CI copies `.env.example`. A test that depends on a flag must set it with `.with_env(..)`.
- **Realtime:** broadcasts that update an open screen use `immediately` (queued ones wait seconds for the worker). See `cms-realtime`.
- **Windows:** a running dev server locks `target/debug/*.exe`. Build and test with `--target-dir target/test`.
- **Files with CRLF and Japanese text:** edit with the editor tools or Python opened with `encoding='utf-8', newline=''`; never round-trip through cp1252.
- **Precognition:** only `Form<T>` handlers get `.middleware(precognitive)`; a `Valid<T>` handler would save during a live check.
- **Migration names:** always create them with `npm run make:migration`. Never hand-number a stamp (`2026_12_16_000003_…`): parallel work picks the same "next" number every time.
- **Uploads in tests:** wrap image uploads in `queue::fake()`. Otherwise `PrepareImageSizes` encodes every size inline and CI's request timeout answers 503. Test the job itself directly.
- **Working in parallel (several agents or worktrees):** work on your own branch, open a pull request against `main` (`gh pr create`), and report its link. Never push to `main` or merge your own PR. One integrator merges PRs one at a time and runs the full suite after each, so collisions are fixed once instead of every session rebasing onto every other. If the integrator reports a conflict or failure, fix it on the same branch.

## Before you say it's done

Load `cms-verify` and run its checklist.
