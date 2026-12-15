# Versions and upgrading

## Versions

The version lives in [Cargo.toml](../Cargo.toml) (`version`) and shows on Admin → System. It follows [Semantic Versioning](https://semver.org/):

- **Patch** (`1.0.1`): fixes only. Safe to deploy as is.
- **Minor** (`1.1.0`): new features. May add migrations and settings, always with defaults that keep today's behaviour unless a security fix needs otherwise.
- **Major** (`2.0.0`): may remove or rename settings, routes, API fields or webhook fields. Read the upgrade notes first.

Before `1.0.0`, a minor release could also contain breaking changes. From `1.0.0`, modules have the same promise: what [module-api.md](module-api.md) lists as stable only breaks in a major release, and anything a minor release changes in its provisional parts is listed under **Upgrade notes** in [CHANGELOG.md](../CHANGELOG.md).

Each release is a git tag (`v1.0.0`) with its CHANGELOG section as the release notes. Between releases, changes collect under **Unreleased**.

### Stable releases and release candidates

- **Stable** (`v2.4.0`): what sites run. New sites start from the newest one (`npx github:Trinity-GK/create-cms`), `npm run cms:update` brings it in, and update alerts announce it. Security fixes go into stable releases ([SECURITY.md](../SECURITY.md)).
- **Release candidate** (`v2.4.0-rc.1`): the next stable release, published early as a GitHub pre-release to try on a staging site. Only fixes go in after the first one (`rc.2`, `rc.3`…), and when one has run for a while without new problems, the same code is released as `v2.4.0`. Nothing takes a release candidate unless asked: `npm run cms:update -- --pre` (the newest release, candidates included) or `--to v2.4.0-rc.1`, and `create-cms --ref v2.4.0-rc.1`. Update alerts never announce one, and a site on a release candidate hears of the stable release that follows it.
- **`main`**: work in progress between releases. Don't run a site on it.

## Knowing when there's a release

Once a day the scheduler runs `cms:check-updates`, which asks the CMS's release list (`UPDATE_CHECK_URL`, its GitHub releases) for the releases since this version. When it's newer than yours:

- **Admin → System** shows it under **Updates**: its name, when it came out, a **What's new** link to its release notes, and how to bring it in. A new major version is marked, since its upgrade notes may need changes first.
  - **What updating means for this site**: the modules of this site it changes, and the CMS core; the database migrations it adds, which run with the deploy; settings new in `.env.example`, and whether this site has them; new modules, which an update doesn't add; how many upgrade notes concern this site; and the modules it changes that this site doesn't have.
  - The notes of every release since this one, each marked as a security fix, a fix or an upgrade note, with the modules it's about. Notes about modules this site doesn't have are put aside, a button away.
  - What it changes comes from GitHub's comparison of this version's tag with the newest release's, and which modules a note is about from what it names (a module's guide, crate, folder, permissions or "the … module"). A site on unreleased work, without a tag, gets the notes alone. Only the site's repository knows the files you changed yourself: `npm run cms:update` lists those the update changes too before it merges ([Updating from the CMS](features/cms-update.md)).
- **Admin → Overview** shows a notice to staff who can manage the system on every site, linking to Admin → System, with the modules of this site it changes and how many upgrade notes concern it.
- Staff with `system.manage` get one notice per release in the admin's bell and by email, as their notification choices say ([Notifications](notifications.md)).

**Check now** on Admin → System asks at once. A check that fails (no network, the release list down) says why there and changes nothing else. The requests carry nothing about your site except the CMS version, in the user agent and the comparison's address. `SCHEDULE_UPDATE_CHECK=off` stops the daily check; the screen then shows whatever **Check now** last found.

The answer is kept in the cache store for 30 days, so with several servers use a shared one (`CACHE_STORE=redis` or `database`), as for rate limits.

## Upgrading

1. **Read** the CHANGELOG from your version up to the new one, above all the **Upgrade notes**.
2. **Back up**: Admin → System → Back up now, or `backup:run`. Download it somewhere safe (see [deployment.md](deployment.md#backups)).
3. **Update the code**: in a site made with create-cms, `npm run cms:update` merges the newest release from `upstream` and, on your machine, also installs packages and runs the migrations (see [getting-started.md](getting-started.md#a-new-site-from-the-cms)). Otherwise `git fetch --tags && git merge v1.0.0`. Fix any conflicts in files you've changed yourself.
4. **Settings**: add new variables from [.env.example](../.env.example) or [docker/compose.env.example](../docker/compose.env.example) if the notes say so.
5. **Build and migrate**: `docker compose build` then `docker compose up -d`. The one-off `migrate` service runs `migrate --force` before the app starts. Without Compose: `npm ci && npm run build:ssr`, `cargo build --release`, then `migrate --force`, then restart the site, admin, worker, scheduler and SSR processes.
6. **Check**: `doctor` reports configuration problems; open the site and the admin.

Migrations only move forward: there are no "down" migrations. To go back, restore the backup from step 2 with `backup:restore <name>` and deploy the previous tag. That's why step 2 isn't optional.

Upgrade one version at a time when several have breaking notes; otherwise jumping straight to the newest is fine, since migrations run in order.

When a feature moves out of one module into a module of its own, the module step of `cms:update` (any module command will do) installs the new module on a site that has the old one, so the site keeps doing what it did:

| Module | Took over | From the module | In |
| --- | --- | --- | --- |
| `sitemap` | `/sitemap.xml` | `seo` | 2.2.0 |

Remove it afterwards with `npm run module:remove <name>` if the site doesn't need it.

## Making a release (maintainers)

A minor or major release starts as a release candidate; a patch release with only fixes can go straight to stable.

1. Move the **Unreleased** entries into a new `## [x.y.z-rc.1] - YYYY-MM-DD` section (`## [x.y.z] - YYYY-MM-DD` for a stable release) and update the compare links at the bottom.
2. Set `version` in `Cargo.toml` and run `cargo check` so `Cargo.lock` follows. For a new major version, also set every first-party module's `cms` range in `module.json` to the new major (`>=2.0.0, <3.0.0`).
3. Run the full checks (`npm run ci -- --full`, see [testing.md](testing.md)). They include every module in `modules.registry.json`, installed, built and tested with this release; tell the authors of any that fail, and take a module off the registry if it stays broken. Then commit as `Release x.y.z`, tag `vx.y.z` and push the tag.
4. Publish a GitHub release for the tag with its CHANGELOG section as the notes. Mark a release candidate as a **pre-release**: create-cms and update alerts go by that mark.
5. Run the release candidate on a staging site with real data for at least a week ([Practising a restore](operations.md#practising-a-restore) and [Load testing](operations.md#load-testing) belong in that). Fixes get a new candidate. When a candidate has held, rename its CHANGELOG section (and any earlier candidates') to `## [x.y.z] - YYYY-MM-DD`, set `version` to `x.y.z`, and release that as stable from the same code.

## Upgrading a 0.x site to 1.0

A site set up from an earlier checkout of `main` upgrades in place with the steps above. Its data, role grants and settings carry over:

- Every migration kept its file name when it moved into a module, so none run twice.
- Renamed permissions (`content.import` → `import.content`, `messages.read` → `contact.read`) are rewritten in every role by a migration.
- Settings that moved into a module's settings are moved by a migration.

Things to check:

- If you build your own Docker image, its server stage now also copies `app/`, `crates/`, `modules/` and `.cargo/` (the site, kernel and module crates of the workspace), as the bundled Dockerfile does.
- Docker Compose passes everything in `docker/compose.env` to the app containers. Settings you added there before (module switches, `BACKUP_ENCRYPTION_KEY`, `SENTRY_DSN`) were ignored until now, so check them before you upgrade.
- `cms.modules.json` lists every first-party module (`everything`). If you edited it by hand, run `npm run module:list`, and `npm run module:add <name>` for anything you want back. The build names a missing requirement, such as `forms` without `contact`.
- Modules' routes are now named after the module (`contact.site.…`, `api.tokens.…`). Code of your own that calls `route('…')` with an old name fails `npm run types:check`, which names it.
- The data export lists module data under `modules` (`modules.contact`, `modules.api` and so on) instead of top-level keys.

## Upgrading a 1.x site to 2.0

In 2.0 the kernel keeps only what every site needs: people, roles and signing in, settings, sites, the audit log, email delivery, backups and the module system ([Kernel and modules](module-plan.md#kernel-and-modules-everything-optional)). The rest is modules, so a site can leave out the admin panel, the account pages, pages or the media library. Your data, role grants and settings carry over.

1. **Start from 1.10** (or 1.11). Read the steps above, and back up first.
2. **Run `npm run cms:update`.** Your site's own copy (1.10's) is fine. After the merge, its module step adds the modules your site had as part of the kernel, so it keeps doing what it did:

   | Module | A module since |
   | --- | --- |
   | `passkeys` | 1.10.0 |
   | `seo`, `content_checks` | 1.11.0 on the `1.x` branch, and 2.0.0 |
   | `admin`, `accounts`, `media`, `pages` | 2.0.0 |

   A module your site already lists, or removed after it became one, is left as it is. `cms.modules.json` now records the CMS version that wrote it (`cms_version`): any module command (`npm run module:list` will do) brings a list from an older CMS up to date this way. If the merge stops on conflicts, fix them, `git commit`, then run `npm run module:list`, `npm install` and `cargo run -- migrate` (from 2.0 on, `npm run cms:update -- --finish` does all three). Until then the build stops and says so, rather than building the site without its admin panel or pages.
3. **Migrate.** `migrate` records the migrations that moved into these modules under the names they had, and changes nothing.
4. **Remove what you don't need**, now that you can: `npm run module:remove accounts` for a site where nobody signs up or manages their own account, or `admin` for a site that brings [its own admin](custom-admin.md). The `minimal` preset is the kernel alone; `headless` is pages, media and the API without the admin.

What changes for a site:

- **Settings:** none were renamed. `cms:prune` no longer empties the trash; the pages module's `pages:prune` does, at the same time (`SCHEDULE_PRUNE`).
- **Addresses:** every URL is unchanged.
- **Route names:** names of moved handlers gained their module's prefix: `admin.pages.edit` is `pages.admin.pages.edit`, `pages.show` is `pages.site.pages.show`, `admin.users.index` is `accounts.admin.users.index`, `profile.edit` is `accounts.settings.profile.edit`. The admin module's own screens keep theirs (`admin.settings.edit`). `npm run types:check` names every `route('…')` call that needs changing.
- **Shared props:** page and module data moved under `modules.<name>`: globals are `modules.pages.globals`, content types `modules.pages.content_types`. The `auth.can` flags for pages, posts, the content model, globals and media are gone; check `auth.permissions` (`pages.view`, `media.manage`, …). `accountPages` says whether the account pages are installed.
- **Data export:** module data is under `modules` (`modules.pages.pages_written`, `modules.media.uploaded`).
- **The admin bundle** is the admin module's: `modules/admin/resources/js/admin`. `@/admin/…` imports still work. Your own staff pages stay in `resources/js/admin/pages/`, and their sidebar entries go in `resources/js/admin/nav.ts`.
- **Tests** that open admin screens need `#[cfg(module = "admin")]`, and tests that use the account screens need `#[cfg(module = "accounts")]`, if your site may run without them.

### Import map for your own code and modules

A module that uses one of these adds the crate to its `Cargo.toml` (`cms-module-pages = { path = "../pages" }`) and the module to `requires` in its `module.json`, with `"cms": ">=2.0.0, <3.0.0"`.

| 1.x | 2.0 |
| --- | --- |
| `cms_kernel::models::{Page, PageTranslation, LocalizedPage, PageRevision, PageLock, PageRedirect, Tag, ContentModel, ContentGlobal, …}` | `cms_module_pages::models::…` |
| Page hooks on `impl Module` (`content_types`, `page_fields`, `blocks`, `block_types`, `content_checks`, `editor_panel`, `page_section`, `share_image`, `describe_page`, …) | `impl PageHooks for YourModule`, registered with `extensions.add::<dyn PageHooks>(self)` in `Module::extend` |
| `cms_kernel::support::{content_types, content_model, markdown, blocks, editing, translating, reviewing, globals, page_paths, shown}`, `seo::{page_seo, PageSeo}` | `cms_module_pages::support::…` |
| `cms_kernel::events::PageWentLive` | `cms_module_pages::events::PageWentLive` |
| Page, post, content model and globals handlers | `cms_module_pages::{site, admin}::…` |
| `Permission::PagesView` and the other page permissions | `cms_module_pages::permissions::PAGES_VIEW`, … (the old names are deprecated constants) |
| `cms_kernel::models::{Media, MediaFolder, ImageSources, MediaUrls}`, the image and media helpers | `cms_module_media::models::…`, `cms_module_media::support::…` |
| `Module::media_uses`, `Module::image_providers` | `impl MediaHooks` |
| `Permission::MediaManage` | `cms_module_media::MANAGE` |
| Registration, password reset, profile, password, sessions, data export and account handlers | `cms_module_accounts::{registrations, password_reset_links, password_resets}`, `cms_module_accounts::settings::…` |
| User, role, two-factor reset and impersonation handlers | `cms_module_accounts::admin::…`, `cms_module_accounts::impersonations` |
| `ResetPasswordEmail`, `EmailChangedEmail`, `NotBreached` | `cms_module_accounts::mail::…`, `cms_module_accounts::breached_passwords::NotBreached` |
| Overview, settings, email, sites, audit log, system and modules handlers | `cms_module_admin::…` |
| The audit log's filters and pruning (`http::handlers::admin::audit_logs`) | `cms_kernel::support::audit::{AuditFilters, filtered, prune, RETENTION_DAYS}` |
| `support::seo::{describe_site, describe_article}` | the seo module's `structured_data::{site, article}` |
| `support::content_checks::{rules, images, headings, links, …}` | the content_checks module's `rules` |
| `@/admin/components/MarkdownEditor.vue` and the editor's `@/admin/lib/{blocks, block-node, content-fields, content-icons}` | `@modules/pages/resources/js/admin/…` |
| `@/site/components/{PageCards, TypeFields, ModuleSections}` | `@modules/pages/resources/js/site/components/…` |

The CHANGELOG's **Upgrade notes** for 2.0.0 list every move, including the provisional parts.
