# Testing

```sh
cargo test                            # everything
cargo test pages                      # by name
cargo test --target-dir target/test   # on Windows while npm run dev holds the main exe
npm run test:postgres                 # on PostgreSQL, in a Docker container (as CI does)
```

Tests run against SQLite, each in a transaction that's rolled back. `TEST_DATABASE_URL` points them at another database: `npm run test:postgres` starts a PostgreSQL container and sets it, and CI's `rust` job tests there when Docker is running ([Local CI](features/local-ci.md#for-developers)). Code that differs between the two goes through `tx.driver()`; a test about one kind of database asks `app::testing::backup_kinds()` (or checks the URL) rather than assuming SQLite. `app::testing::configure()` sets the testing environment (`APP_ROLE=all`); add `.with_env(...)` for a variant app and use it with `#[laravel::test(app = my_app)]`. Don't rely on `.env`: CI copies `.env.example`, so set any flag a test depends on explicitly.

The kernel's tests are in `tests/kernel/`, one test binary (`cargo test --test kernel`); they pass with no modules installed (the `minimal` preset). `tests/custom_admin.rs` is a binary of its own, since its admin replacement holds for the whole process, and `tests/modules.rs` holds the modules' tests:

| File | Covers |
| --- | --- |
| `auth.rs`, `two_factor.rs`, `security.rs`, `turnstile.rs` | Sign-in, 2FA, throttles, CSP, sudo mode, proxies, bot checks |
| `document.rs` | Markdown and its sanitizing |
| `platform.rs` | The audit log, health |
| `services.rs` | Site/admin separation, and a site without the admin module |
| `api.rs` | The token API's framework |
| `deployment.rs`, `doctor.rs`, `operations.rs` | Object storage, CDN headers, startup checks, `laravel doctor`, backups and the schedule |
| `realtime.rs` | Channels and broadcasts |
| `showcase.rs` | Showcase mode |
| `../custom_admin.rs` | A site's own admin in place of the admin module |
| `../modules.rs` | Every installed module's tests (`modules/<name>/tests/mod.rs`) |
| `audit_translations.rs`, `demo.rs` | Audit log translations, the demo accounts |

Each module's tests are in `modules/<name>/tests/`. The admin module's cover access to the panel, the audit log, settings, email delivery, sites and the system screens; the accounts module's cover users and roles, the account pages, registration, password resets, impersonation, and taking your data with you or deleting your account (`data.rs`); the media module's cover the library, folders, uploads, focal points and crops, resized copies and image markup. The pages module's ([modules/pages/tests](../modules/pages/tests)) cover pages, posts and other types (`page_screens.rs`, `posts.rs`, `content_model.rs`, `globals.rs`, `tags.rs`), revisions, the trash and approvals (`trash_and_revisions.rs`, `approvals.rs`), translations (`languages.rs`), locks and live updates (`editing_locks.rs`, `live_updates.rs`), checks before publishing (`content_checks.rs`), the page cache and SEO (`caching.rs`, `seo.rs`, `page_seo.rs`), several sites (`multi_site.rs`), the editor's JSON endpoints and live validation (`editor_api.rs`, `live_validation.rs`), the content AI tools (`ai_tools.rs`), the welcome page, demo and showcase content (`seeding.rs`), and the media library's record of what pages use (`media_usage.rs`). Run one module's with `cargo test --test modules -- pages::`.

A test that needs a module its own module (or the kernel) doesn't require goes behind `#[cfg(module = "pages")]`: each installed module sets that cfg in the site crate, so the `minimal` preset builds the kernel's tests without the pages module's types. The kernel's tests do this where they check what pages add (the data export, a deleted author's pages). The admin panel and the account pages are modules too: a test that opens an `/admin` screen needs `#[cfg(module = "admin")]`, and one that uses the account pages `#[cfg(module = "accounts")]`, since the `minimal` and `headless` presets run the tests without them.

The insights module counts requests in one buffer per process, so `app::testing::configure()` switches it off (`INSIGHTS_ENABLED=false`) and only its own tests switch it on.

Fakes: `storage::fake("s3")`, `broadcast::fake()`, `mail::fake()`, `queue::fake()`. Inertia pages: `.assert_inertia().component(..).equals(..)`; server head: `.assert_head().title(..)`.

Each business rule in [business-rules.md](business-rules.md) names its test (`page_12_...` proves PAGE-12).

## Browser tests

The Rust tests check the server; [Playwright](https://playwright.dev) tests in [e2e/](../e2e) check what people actually see, in Chromium:

```sh
npm run build:ssr                     # the tests use the production build (stop npm run dev first)
npx playwright install chromium       # once
npm run test:e2e
```

[scripts/e2e-server.mjs](../scripts/e2e-server.mjs) prepares a fresh demo database (`storage/app/e2e.sqlite`), then starts the SSR server and the admin (http://localhost:8041) and site (http://127.0.0.1:8040) services the way production runs them: built assets, server rendering and the strict CSP. `E2E_PORT` moves the site (8040 by default), the admin (the next port) and the SSR server (5700 above), so two checkouts can run their browser tests at once; `npm run ci` picks free ones itself. It builds the app into `target/e2e`, or uses `E2E_BINARY`. While `npm run dev` runs, the services start from `target/e2e-base` (links to this checkout, without `public/hot`), so they use the production build instead of the dev server. `auth.setup.ts` signs in once as the demo admin and customer; specs reuse those sessions with `test.use({ storageState: AUTH.admin })`.

Every test fails on a browser console error or uncaught exception (the `consoleErrors` fixture in [fixtures.ts](../e2e/fixtures.ts)), so CSP violations and hydration mismatches can't slip through. Tests run one at a time against one database, in file order. Add a test here for anything that only breaks in the browser: forms, editors, navigation, server rendering.

| File | Covers |
| --- | --- |
| `site.spec.ts` | Home, menus, server-rendered HTML, languages, search, contact form, 404 |
| `account.spec.ts` | A customer's dashboard and account pages |
| `admin.spec.ts` | Publishing a page, editing a menu, settings, each seen on the site |
| `editing.spec.ts`, `content-checks.spec.ts` | A save over a newer version is refused and keeps the text; the checks panel and publishing with errors |
| `block-editor.spec.ts` | The visual editor: a block added through its form, a body with a table kept in Markdown |
| `modules.spec.ts` | Module settings, permissions, fields, screens and submenus |
| `passkeys.spec.ts` | Adding a passkey and signing in with it |
| `members.spec.ts` | Members' modules, member and staff in turn: an entry sent, approved, reported and taken down; a public profile shown and hidden by staff. Staff's links to the site must be on the site's address |

A failed run keeps a trace in `test-results/` (`npx playwright show-trace <file>`); CI uploads it as an artifact.

## CI

CI runs on your machine: `npm run ci` ([scripts/ci.mjs](../scripts/ci.mjs)) runs these jobs, independent ones at the same time (each logs to `target/ci/`). A failure doesn't stop the others; `npm run ci -- --failed` runs just the failed ones again. Run it before merging. Without arguments it runs only what the changes since `origin/main` need, down to the test files and modules they touch (`--plan` shows it, `--all` runs every job; see [Local CI](features/local-ci.md)).

- **rust:** `cargo fmt --check`, clippy (warnings fail) and the tests, on PostgreSQL when Docker is running. The generated types and routes must also be up to date. A test that fails at boot because SQLite was still busy with an earlier test's copy of the database ("database is locked" while claiming it, a race in the framework's test setup) is run once more by name, and CI says so; any other failure fails the job ([scripts/lib/test-retry.mjs](../scripts/lib/test-retry.mjs)).
- **frontend:** a build with SSR, then `npm run check`, `types:check` and `translations:check`.
- **audit:** `cargo deny check advisories` and `npm run audit`.
- **e2e:** the browser tests on the production build. `npm run dev` can keep running.
- **restore-drill:** when a migration or the backup code changed, `npm run drill:restore` takes a backup of a demo database, changes it, restores it and checks every row came back ([Operations](operations.md#practising-a-restore)), on PostgreSQL when Docker is running.

Every `git push` first runs the quick checks (`npm run ci -- quick`: formatting, lint, the scripts' own tests (`npm run test:scripts`), translations and the generated types and routes, a minute or two). `npm install` turns this hook on (`.githooks/pre-push`); `git push --no-verify` skips it.

`npm run ci -- rust frontend` runs only the jobs you name. `npm run ci -- presets` checks `minimal` and `headless`, the two presets without the admin module, by running their tests on SQLite, and the module round trip. `npm run ci -- --full` also checks the `make:resource` scaffold, builds the `blog` and `site` presets, the other UI kits and the modules in `modules.registry.json`, each in a throwaway worktree of `HEAD`. This takes much longer. On Windows, set `CARGO_TARGET_DIR=target/test` so a running dev server's locked exe doesn't block the build.

On GitHub, every pull request to `main` runs the fast part of this ([.github/workflows/pr.yml](../.github/workflows/pr.yml)): formatting, lint and the scripts' tests always, then the `rust`, `frontend`, `audit` and `restore-drill` jobs its changes need, planned as `npm run ci` plans them, with the Rust tests narrowed the same way. Browser tests, presets, the scaffold and the other UI kits aren't in it. [.github/workflows/ci.yml](../.github/workflows/ci.yml) runs all the jobs, but only when started by hand (Actions → CI → Run workflow).

## Fuzzing

What the CMS reads from people it doesn't fully trust has fuzz targets in [fuzz/](../fuzz): [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) feeds each one inputs that libFuzzer keeps changing, and a target fails on a crash, a hang, runaway memory, or HTML that could run script. The HTML checks read the output with html5ever's tokenizer, as a browser would, and fail on a tag or attribute outside the cleaner's allowlist or a `javascript:`, `vbscript:` or `data:` address ([fuzz/src/lib.rs](../fuzz/src/lib.rs)).

| Target | Feeds |
| --- | --- |
| `plugin_package` | Any bytes to `package::read`, as an uploaded `.cmsplugin` |
| `plugin_manifest` | A `plugin.json` and block templates to `package::check`, past the zip |
| `plugin_template` | A block template, filled in with hostile values that must stay escaped |
| `plugin_code` | A `plugin.wasm` to `runtime::compile` (a core module is wrapped into a component first) |
| `plugin_sandbox` | Generated WebAssembly run in the plugins' engine with their limits: it must stop within a block's fuel and stay under the memory and table caps |
| `page_markdown` | A page body to `to_safe_html`, and HTML to `markdown::clean` (plugin page sections); cleaning twice must change nothing |
| `comment_markdown` | A comment to the comments' Markdown, against the comment subset |
| `import_wordpress` | Any bytes as a WordPress export, then each post through to a page body |
| `import_html` | A WordPress post's HTML to Markdown, then to a page body |
| `import_markdown_zip` | Any bytes as an uploaded zip of Markdown files |

```sh
cargo install cargo-fuzz
npm run fuzz                               # every target, 60 seconds each
npm run fuzz -- page_markdown --seconds 600
```

The targets run on the pinned stable toolchain without a sanitizer (the code is safe Rust; AddressSanitizer would need nightly), with debug assertions on. A target's corpus grows in `fuzz/corpus/<target>` (ignored by git) from the seeds committed in `fuzz/seeds/<target>`; add an input there when it reaches something new. A failing input is saved in `fuzz/artifacts/<target>/`: `cargo fuzz run <target> -s none -a fuzz/artifacts/<target>/<file>` replays it. Fix the code, and add a test with the input next to the code it broke.

On GitHub, [.github/workflows/fuzz.yml](../.github/workflows/fuzz.yml) runs every target for ten minutes each week, for 30 seconds on a pull request that changes the code they cover, and for as long as you like by hand (Actions → Fuzzing → Run workflow). A failing input is uploaded as the run's `fuzz-artifacts`.
