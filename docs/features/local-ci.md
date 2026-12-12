# Local CI and the pre-push hook

CI runs on your own machine. `npm run ci` runs the same jobs as the GitHub workflow, independent ones at the same time, and the first failure stops the rest. Before every `git push`, a hook runs the quick part of it, so formatting slips and stale generated files never reach the remote. GitHub Actions only runs when someone starts it by hand.

## Settings

| Setting | Effect |
| --- | --- |
| `CARGO_TARGET_DIR` | Where Cargo builds. On Windows, set `target/test` so a running dev server's locked exe doesn't block the build |
| `CI_SCCACHE` | `0` builds without [sccache](https://github.com/mozilla/sccache) even where it's installed |
| `SCCACHE_CACHE_SIZE` | How big the shared cache may grow, `20G` unless set |
| `core.hooksPath` (git config) | `.githooks`, set by `npm install` (the `prepare` script), which turns the pre-push hook on |

## For developers

```sh
npm run ci                    # what your changes since main need (see below)
npm run ci -- --plan          # show what that would run, without running it
npm run ci -- --all           # rust, frontend, audit and e2e, whatever changed
npm run ci -- rust frontend   # only the jobs you name, in full
npm run ci -- --full          # also scaffold, presets, ui-kits and registry (much longer)
npm run ci -- quick           # what the pre-push hook runs
```

**Only what changed.** Without arguments, `npm run ci` compares your branch (committed or not) with
`origin/main` (`--base <ref>` for another) and runs what those files can break
([scripts/lib/ci-plan.mjs](../../scripts/lib/ci-plan.mjs)):

| Changed | Runs |
| --- | --- |
| Docs and other Markdown | Only the quick checks |
| One file in `tests/` | That test file |
| A module's tests | That module's tests |
| A module's code | Its tests and unit tests, those of modules that depend on it, the kernel test files that name it, and the frontend and browser tests |
| The kernel (`src/`, `database/`, `Cargo.toml`), or server translations | Every Rust test, plus the frontend and browser tests for `src/` |
| Frontend files and module pages | The frontend job and the browser tests |
| `Cargo.lock` or `package-lock.json` | Also the audit |
| Anything else, such as `scripts/` | Everything |

Formatting and clippy always cover the whole workspace. Before merging something risky, `--all` runs
the lot.

**A shared build cache.** Install [sccache](https://github.com/mozilla/sccache) (`cargo install sccache`,
or the binary from its releases on your `PATH`) and CI uses it by itself: every crate compiled for one
job, preset or worktree is kept, and the next build of the same crate anywhere is copied from the
cache instead of compiled. A fresh worktree's first run, and the presets in `--full`, then compile
little more than what changed, and less compiling at once means less memory. Incremental builds are
off while it's on, since sccache can't cache them. The run ends with how many crates came from the
cache. Without sccache, CI builds as before.

| Job | Runs |
| --- | --- |
| `rust` | `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, then checks the generated types and routes are current |
| `frontend` | `npm run build:ssr`, `npm run check`, `npm run types:check`, `npm run translations:check` |
| `audit` | `cargo deny check advisories` and `npm run audit` |
| `e2e` | The Playwright browser tests on the production build, beside `npm run dev` if it's running |
| `scaffold` | In a throwaway worktree of `HEAD`: `make:resource` for a sample resource, then clippy, its tests and the frontend checks |
| `ui-kits` | In a throwaway worktree: `npm run ui:set` for each [UI kit](ui-kits.md) other than `cms.ui.json`'s, then the frontend checks. Also runs without `--full` when a kit changes |
| `presets` | In throwaway worktrees: `npm run setup -- --preset` for `minimal`, `blog` and `site`, each built and tested; for `minimal`, adding every module back must restore the committed files |
| `quick` | `cargo fmt --check`, `npm run check`, `npm run translations:check` and the generated types and routes |

The generated-files check runs `types:generate` and `routes:generate`. If they change anything under `resources/js/shared`, it shows the diff and fails with "The generated types or routes were out of date: they are updated now, so review and commit them." The files are already fixed: review and commit them.

**The pre-push hook** ([.githooks/pre-push](../../.githooks/pre-push)) runs `node scripts/ci.mjs quick` before each push and takes a minute or two. When it fails, fix the cause and push again:

| Failure | Fix |
| --- | --- |
| `cargo fmt --check` | `cargo fmt` |
| `npm run check` | `npm run check:fix`, then fix what's left by hand |
| `translations:check` | Add the missing Japanese entries to `resources/lang/ja/*.json` or the module's `lang/ja/` |
| Generated types or routes | Commit the files the check just regenerated |

If the hook doesn't run at all, `npm install` hasn't set the hooks path yet: run it, or `git config core.hooksPath .githooks`.

## Limits and gotchas

- `npm run ci` is what a change must pass before it's merged. The hook is only the quick part: tests, clippy and the browser tests aren't in it.
- `git push --no-verify` skips the hook. Don't use it to get past a failure; the next full CI run fails on the same thing.
- `e2e` builds the production assets and runs on its own ports (8040 and up) and folder, so `npm run dev` can keep running.
- The sccache cache is in your user folder (`%LOCALAPPDATA%\Mozilla\sccache` on Windows, `~/.cache/sccache` on Linux) and is pruned to its size by itself. `sccache --stop-server` stops its background server; `sccache --zero-stats` resets the counts.
- `scaffold`, `presets` and `ui-kits` make temporary git worktrees and run `npm ci` in each, so they take a long time and need network access.
- On a branch from before the hook existed, the hook does nothing (it looks for the `quick` job in `scripts/ci.mjs`).

## See also

- [Testing](../testing.md#ci), [Writing tests](writing-tests.md), [Generators](generators.md)
- [scripts/ci.mjs](../../scripts/ci.mjs), [.githooks/pre-push](../../.githooks/pre-push), [.github/workflows/ci.yml](../../.github/workflows/ci.yml)
