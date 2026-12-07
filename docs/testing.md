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
| `realtime.rs`, `examples.rs` | Channels, broadcasts, examples |
| `audit_translations.rs`, `demo.rs` | Audit log translations, demo seeder |

Fakes: `storage::fake("s3")`, `broadcast::fake()`, `mail::fake()`, `queue::fake()`. Inertia pages: `.assert_inertia().component(..).equals(..)`; server head: `.assert_head().title(..)`.

Each business rule in [business-rules.md](business-rules.md) names its test (`page_12_...` proves PAGE-12).

## CI

[.github/workflows/ci.yml](../.github/workflows/ci.yml) runs on every push:

- Rust: `cargo fmt --check`, clippy (warnings fail), tests, and generated types and routes must be up to date
- Frontend: build with SSR, `npm run check`, `types:check`, `translations:check`
