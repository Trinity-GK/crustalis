# Versions and upgrading

## Versions

The version lives in [Cargo.toml](../Cargo.toml) (`version`) and shows on Admin → System. It follows [Semantic Versioning](https://semver.org/):

- **Patch** (`1.0.1`): fixes only. Safe to deploy as is.
- **Minor** (`1.1.0`): new features. May add migrations and settings, always with defaults that keep today's behaviour unless a security fix needs otherwise.
- **Major** (`2.0.0`): may remove or rename settings, routes, API fields or webhook fields. Read the upgrade notes first.

Before `1.0.0`, a minor release could also contain breaking changes. From `1.0.0`, modules have the same promise: what [module-api.md](module-api.md) lists as stable only breaks in a major release, and anything a minor release changes in its provisional parts is listed under **Upgrade notes** in [CHANGELOG.md](../CHANGELOG.md).

Each release is a git tag (`v1.0.0`) with its CHANGELOG section as the release notes. Between releases, changes collect under **Unreleased**.

## Knowing when there's a release

Once a day the scheduler runs `cms:check-updates`, which asks the CMS's release list (`UPDATE_CHECK_URL`, its GitHub releases) for the newest release. When it's newer than yours:

- **Admin → System** shows it under **Updates**: its name, when it came out, a **What's new** link to its release notes, and how to bring it in. A new major version is marked, since its upgrade notes may need changes first.
- **Admin → Overview** shows a notice to staff who can manage the system on every site, linking to Admin → System.
- Staff with `system.manage` get one notice per release in the admin's bell and by email, as their notification choices say ([Notifications](notifications.md)).

**Check now** on Admin → System asks at once. A check that fails (no network, the release list down) says why there and changes nothing else. The request carries nothing about your site except the CMS version in its user agent. `SCHEDULE_UPDATE_CHECK=off` stops the daily check; the screen then shows whatever **Check now** last found.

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

## Making a release (maintainers)

1. Move the **Unreleased** entries into a new `## [x.y.z] - YYYY-MM-DD` section and update the compare links at the bottom.
2. Set `version` in `Cargo.toml` and run `cargo check` so `Cargo.lock` follows. For a new major version, also set every first-party module's `cms` range in `module.json` to the new major (`>=2.0.0, <3.0.0`).
3. Run the full checks (`npm run ci -- --full`, see [testing.md](testing.md)). They include every module in `modules.registry.json`, installed, built and tested with this release; tell the authors of any that fail, and take a module off the registry if it stays broken. Then commit as `Release x.y.z`, tag `vx.y.z` and push the tag.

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
