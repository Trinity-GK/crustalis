# Versions and upgrading

## Versions

The version lives in [Cargo.toml](../Cargo.toml) (`version`) and shows on Admin → System. It follows [Semantic Versioning](https://semver.org/):

- **Patch** (`0.2.1`): fixes only. Safe to deploy as is.
- **Minor** (`0.3.0`): new features. May add migrations and settings, always with defaults that keep today's behaviour unless a security fix needs otherwise.
- **Major** (`1.0.0`): may remove or rename settings, routes, API fields or webhook fields. Read the upgrade notes first.

Until `1.0.0`, a minor release may also contain breaking changes; they're always listed under **Upgrade notes** in [CHANGELOG.md](../CHANGELOG.md).

Each release is a git tag (`v0.2.0`) with its CHANGELOG section as the release notes. Between releases, changes collect under **Unreleased**.

## Upgrading

1. **Read** the CHANGELOG from your version up to the new one, above all the **Upgrade notes**.
2. **Back up**: Admin → System → Back up now, or `backup:run`. Download it somewhere safe (see [deployment.md](deployment.md#backups)).
3. **Update the code**: `git fetch --tags && git checkout v0.2.0` (or merge the tag into your fork). Fix any conflicts in files you've changed yourself.
4. **Settings**: add new variables from [.env.example](../.env.example) or [docker/compose.env.example](../docker/compose.env.example) if the notes say so.
5. **Build and migrate**: `docker compose build` then `docker compose up -d`. The one-off `migrate` service runs `migrate --force` before the app starts. Without Compose: `npm ci && npm run build:ssr`, `cargo build --release`, then `migrate --force`, then restart the site, admin, worker, scheduler and SSR processes.
6. **Check**: `doctor` reports configuration problems; open the site and the admin.

Migrations only move forward: there are no "down" migrations. To go back, restore the backup from step 2 with `backup:restore <name>` and deploy the previous tag. That's why step 2 isn't optional.

Upgrade one version at a time when several have breaking notes; otherwise jumping straight to the newest is fine, since migrations run in order.

## Making a release (maintainers)

1. Move the **Unreleased** entries into a new `## [x.y.z] - YYYY-MM-DD` section and update the compare links at the bottom.
2. Set `version` in `Cargo.toml` and run `cargo check` so `Cargo.lock` follows.
3. Run the full checks (see [testing.md](testing.md)), commit as `Release x.y.z`, tag `vx.y.z` and push the tag.
