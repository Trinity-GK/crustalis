# Updating the CMS

Each site is its own repository, cloned from the CMS. Admin → System tells the site's staff when a newer release is out ([Versions and upgrading](../upgrading.md#knowing-when-theres-a-release)). `npm run cms:update` brings it into the repository: it fetches the CMS, shows what changed since your version, and after you agree merges the release, installs packages, keeps each module's requirements installed and runs the migrations.

## Settings

| Setting | Effect |
| --- | --- |
| The `upstream` git remote | Where the CMS is fetched from. Sites made with `create-cms` have it; otherwise add it (below) |
| `version` under `[workspace.package]` in `Cargo.toml` | Your current version: the CHANGELOG is shown from here on |

## For developers

Back up the database first: migrations only go forward ([Backups](backups.md)).

```sh
npm run cms:update                   # the newest stable release
npm run cms:update -- --pre          # the newest release, release candidates included
npm run cms:update -- --to v1.2.0    # a given release
npm run cms:update -- --to main      # unreleased work on the CMS's main branch
npm run cms:update -- --yes          # don't ask before merging
npm run ci                           # then check everything
```

What it does, in order ([scripts/update.mjs](../../scripts/update.mjs)):

1. Stops if the working tree has uncommitted changes, so the update is a merge of its own.
2. Stops if there's no `upstream` remote, and prints how to add one.
3. Fetches `upstream` with its tags, and picks the newest `v*` tag (or your `--to`). It stops if that's already merged.
4. Shows the CHANGELOG sections newer than your version (with **Unreleased** for `--to main`), including their upgrade notes.
5. Shows what the release changes for this site: the modules of yours it changes, those it changes that the site doesn't have, and the files you changed yourself that it changes too, marking those the merge will stop on (found with `git merge-tree`, git 2.38 or newer, without touching your files; [scripts/lib/overlap.mjs](../../scripts/lib/overlap.mjs)).
6. Asks "Merge …? Back up the database first." unless you passed `--yes`.
7. Runs `git merge --no-edit` on the release.
8. Runs `npm install`, then `module:set` with your current `cms.modules.json`, which installs any module a module now requires, then `cargo run -- migrate`.

Adding the remote by hand, for a site cloned without `create-cms`:

```sh
git remote add upstream https://github.com/Trinity-GK/crustalis.git
git remote set-url --push upstream DISABLED
```

The second line makes sure nothing is ever pushed to the CMS by mistake.

**When the merge stops on conflicts**, fix them and commit, then finish by hand:

```sh
git add -A && git commit
npm install
cargo run -- migrate
```

`git merge --abort` puts everything back instead.

After a successful run, read the upgrade notes it showed, run `npm run ci`, and commit any files the module step changed (`cms.modules.json`, `Cargo.toml`, `.env.example`, generated types). Deploying the update is the same as any deploy ([Versions and upgrading](../upgrading.md#upgrading)).

## Limits and gotchas

- It updates your machine's copy only. Production gets the change when you deploy, where `migrate --force` runs as the release step.
- Kernel files you changed yourself are where conflicts come from. Keep your own code in your own modules and in `resources/` so updates merge cleanly.
- New settings from a release aren't added to your `.env`. Compare with `.env.example` when the notes mention one.
- Upgrade one major version at a time when several have breaking notes.
- `--to` takes a tag or `main`; anything else must name a commit git knows after the fetch, or it stops with "There's no release or branch".

## See also

- [Versions and upgrading](../upgrading.md), [Getting started](../getting-started.md#a-new-site-from-the-cms), [Backups](backups.md), [Local CI](local-ci.md)
- [scripts/update.mjs](../../scripts/update.mjs), [CHANGELOG.md](../../CHANGELOG.md)
