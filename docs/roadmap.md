# Roadmap

What the next releases are meant to contain. Versions follow [Semantic Versioning](upgrading.md#versions):
minor releases add features and keep the stable [module API](module-api.md); anything that breaks it
waits for 2.0. The order below is the plan, not a promise of dates, and a release may grow or shrink
as work lands. The design notes behind 1.0 are in [The module plan](module-plan.md).

| Version | Theme | Status |
| --- | --- | --- |
| [1.1](#11-notifications-and-faster-images) | Notifications and faster images | Released (`v1.1.0`) |
| [1.2](#12-multi-site-finished) | Multi-site, finished | Released (`v1.2.0`) |
| [1.3](#13-editorial-workflow) | Editorial workflow | Released (`v1.3.0`) |
| [1.4](#14-provisional-features-become-modules) | Provisional features become modules | Released (`v1.4.0`) |
| [1.5](#15-ecosystem) | Ecosystem | Next |
| [2.0](#20-everything-is-a-module) | Everything is a module | Later |

Every release also takes in dependency updates and security fixes as they come, and ships with
Japanese translations for every new string.

## 1.1: notifications and faster images

Everything under **Unreleased** in the [CHANGELOG](../CHANGELOG.md). In short:

- **Notifications:** a live bell in the admin, email, and each person's choices per kind
  ([Notifications](notifications.md)), with the `notices` module hooks.
- **Images:** `IMAGE_FORMATS` (WebP by default instead of AVIF), resized copies made on first request
  instead of at upload, and lossy WebP.
- **Modules:** feeds became a module; modules from other repositories (`module:add github:…`); the
  `HeaderItem.vue` top-bar convention.
- **Tooling:** `npm run cms:update`, `npm run images:push`, the pre-push checks, and a feature guide
  in `docs/features/`.
- **Fixes:** translation saves respect the editing lock and refuse stale versions.

**To release:** move the Unreleased entries into `## [1.1.0]`, bump `version` in `Cargo.toml` and tag
`v1.1.0` ([Making a release](upgrading.md#making-a-release-maintainers)).

## 1.2: multi-site, finished

Today host resolution, per-site pages, menus, settings and caches, and the admin site switcher work;
the rest is listed under [Status in Multi-site](multi-site.md#status). This release finishes it, in
this order:

1. **Roles per site** (done): a role for one site replaces someone's role everywhere else, and the
   switcher lists each person's own sites. Existing roles keep applying everywhere, so upgrading
   needs no data migration.
2. **Per-site slugs** (done): `/about` can exist on every site, and so can a translation's slug or an
   old address.
3. **Media per site** (done), with a shared library option.
4. **`site_id` on everything else** (done): third-party scripts, redirects and the 404 log, forms,
   contact messages, tags, the audit log, CSP reports, webhooks, analytics and the newsletter, and
   revisions and changes named by ID.
5. **Scheduled tasks per site** (done): publishing, `cms:prune` and the link checker loop over the
   sites; site search filters by site. OG images and the content cache were already keyed by site.
6. **Languages per site** (done): each site offers some of the app's languages, with its own default.
7. **Sites in the admin** (done): admins create and edit sites, their host names, languages and media
   sharing under System › Sites.

**Done when:** two sites on one installation have their own editors, slugs, media and languages, and
`tests/multi_site.rs` proves no screen or ID reaches across.

## 1.3: editorial workflow

Small features that make working together smoother, most of them building on notifications:

- **More notices** (done): proposers hear when their change is approved or turned down; authors hear about
  comments on their own posts; a daily digest email for people who'd rather not get one email each.
- **More channels** (done): Slack, Microsoft Teams or any webhook as a notification channel, chosen per
  kind like email.
- **Translations** (done): revisions of their own (today only the original page keeps them), and catching
  two people creating the *first* translation in a language at the same moment.
- **Passkeys count as two-factor** (done) for staff when `REQUIRE_STAFF_2FA` is on, so an authenticator app
  becomes optional for people with a passkey.
- **Content types from modules** (done): a hook to add a content type and its sidebar entry, instead of
  editing `AdminLayout.vue`.

## 1.4: provisional features become modules

The features [module-api.md](module-api.md#provisional) lists as provisional move out of the kernel,
one pull request each, the way the feeds did in 1.1. Each is **installed by default**, so an
upgrading site keeps it, and each move keeps its migrations, permission keys and settings:

- OG images (done: the og_images module). SEO tags, the sitemap and `robots.txt` stay in the kernel:
  every public page and module uses `seo::describe`, so a site without them isn't a site
- Search (done)
- Menus (done)
- Third-party scripts and consent (done)
- Social login (done) and magic links (done). Passkeys stay in the kernel: they count as the staff
  second factor (`User::owes_two_factor`), which modules shouldn't be able to remove
- Fonts (done) and content icons (done: the menus module's)
- Image providers, gaining imgix and Bunny Optimizer alongside local, imgproxy and Cloudflare (done: the image_providers module)

**Done when:** each can be removed with `npm run module:remove` and the kernel still builds and passes
its tests, and the provisional list in [module-api.md](module-api.md) is empty apart from what 2.0
moves.

## 1.5: ecosystem

- **A registry with modules in it:** `modules.registry.json` is empty today, so `npm run module:search`
  finds nothing. Publish the first modules from their own repositories and list them.
- **Compatibility checks:** each listed module is built and tested against every CMS release.
- **Docs per module**, generated from its manifest and config section.
- **GitHub Actions:** CI runs on every pull request again (today it runs locally with `npm run ci`).

## 2.0: everything is a module

The last step of the [kernel and modules plan](module-plan.md#kernel-and-modules-everything-optional):
pages, media, accounts and the admin shell become modules, so the kernel is the framework layer and a
headless or API-only site installs only what it needs.

Because every module builds on those, this changes the module API. 2.0 collects the breaking changes
that wait for it, with an upgrade guide and data migrations, so a 1.x site upgrades in place.

## Not planned

- **Separate databases per customer** (multi-tenancy in Loco's sense). Multi-site shares one database.
- **Static site generation.** Pages are rendered on the server and cached, which keeps editing instant.
