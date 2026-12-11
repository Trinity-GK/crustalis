# Testing

```sh
cargo test                            # everything
cargo test pages                      # by name
cargo test --target-dir target/test   # on Windows while npm run dev holds the main exe
```

Tests run against SQLite, each in a transaction that's rolled back. `app::testing::configure()` sets the testing environment (`APP_ROLE=all`); add `.with_env(...)` for a variant app and use it with `#[laravel::test(app = my_app)]`. Don't rely on `.env`: CI copies `.env.example`, so set any flag a test depends on explicitly.

| File | Covers |
| --- | --- |
| `auth.rs`, `two_factor.rs`, `security.rs` | Sign-in, 2FA, throttles, CSP, sudo mode, proxies |
| `pages.rs`, `approvals.rs`, `languages.rs`, `document.rs` | Pages, revisions, approvals, translations, Markdown |
| `admin.rs`, `platform.rs` | Users, roles, audit log, media, settings, health, system |
| `services.rs` | Site/admin separation |
| `caching.rs`, `responsive_images.rs` | Page cache, image markup |
| `api.rs`, `editor_api.rs`, `precognition.rs` | Token API, JSON endpoints, live validation |
| `deployment.rs` | Object storage, CDN headers, startup checks, schedule |
| `realtime.rs` | Channels and broadcasts |
| `modules.rs` | Every installed module's tests (`modules/<name>/tests/mod.rs`), such as the examples |
| `audit_translations.rs`, `demo.rs` | Audit log translations, demo seeder |

Fakes: `storage::fake("s3")`, `broadcast::fake()`, `mail::fake()`, `queue::fake()`. Inertia pages: `.assert_inertia().component(..).equals(..)`; server head: `.assert_head().title(..)`.

Each business rule in [business-rules.md](business-rules.md) names its test (`page_12_...` proves PAGE-12).

## Browser tests

The Rust tests check the server; [Playwright](https://playwright.dev) tests in [e2e/](../e2e) check what people actually see, in Chromium:

```sh
npm run build:ssr                     # the tests use the production build (stop npm run dev first)
npx playwright install chromium       # once
npm run test:e2e
```

[scripts/e2e-server.mjs](../scripts/e2e-server.mjs) prepares a fresh demo database (`storage/app/e2e.sqlite`), then starts the SSR server and the admin (http://localhost:8041) and site (http://127.0.0.1:8040) services the way production runs them: built assets, server rendering and the strict CSP. `E2E_PORT` moves the site (8040 by default), the admin (the next port) and the SSR server (5700 above), so two checkouts can run their browser tests at once; `npm run ci` picks free ones itself. It builds the app into `target/e2e`, or uses `E2E_BINARY`. `auth.setup.ts` signs in once as the demo admin and customer; specs reuse those sessions with `test.use({ storageState: AUTH.admin })`.

Every test fails on a browser console error or uncaught exception (the `consoleErrors` fixture in [fixtures.ts](../e2e/fixtures.ts)), so CSP violations and hydration mismatches can't slip through. Tests run one at a time against one database, in file order. Add a test here for anything that only breaks in the browser: forms, editors, navigation, server rendering.

| File | Covers |
| --- | --- |
| `site.spec.ts` | Home, menus, server-rendered HTML, languages, search, contact form, 404 |
| `account.spec.ts` | A customer's dashboard and account pages |
| `admin.spec.ts` | Publishing a page, editing a menu, settings, each seen on the site |

A failed run keeps a trace in `test-results/` (`npx playwright show-trace <file>`); CI uploads it as an artifact.

## CI

CI runs on your machine: `npm run ci` ([scripts/ci.mjs](../scripts/ci.mjs)) runs these jobs in order and stops at the first failure. Run it before merging. Without arguments it runs only what the changes since `origin/main` need, down to the test files and modules they touch (`--plan` shows it, `--all` runs every job; see [Local CI](features/local-ci.md)).

- **rust:** `cargo fmt --check`, clippy (warnings fail) and the tests. The generated types and routes must also be up to date.
- **frontend:** a build with SSR, then `npm run check`, `types:check` and `translations:check`.
- **audit:** `cargo deny check advisories` and `npm run audit`.
- **e2e:** the browser tests on the production build. Stop `npm run dev` first.

Every `git push` first runs the quick checks (`npm run ci -- quick`: formatting, lint, translations and the generated types and routes, a minute or two). `npm install` turns this hook on (`.githooks/pre-push`); `git push --no-verify` skips it.

`npm run ci -- rust frontend` runs only the jobs you name. `npm run ci -- --full` also checks the `make:resource` scaffold and every module preset, each in a throwaway worktree of `HEAD`. This takes much longer. On Windows, set `CARGO_TARGET_DIR=target/test` so a running dev server's locked exe doesn't block the build.

[.github/workflows/ci.yml](../.github/workflows/ci.yml) runs the same jobs on GitHub, but only when started by hand (Actions → CI → Run workflow).
