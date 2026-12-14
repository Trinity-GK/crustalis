# Writing tests

Tests are ordinary Rust feature tests: each one gets a fresh application on SQLite, makes HTTP requests against it, and checks the response, the database and what was sent. Fakes stand in for mail, the queue, broadcasts and storage, so nothing leaves the machine. Browser tests with Playwright cover what only breaks in a real browser.

## Settings

Tests don't read `.env`: CI copies `.env.example`, and `app::testing::configure()` sets the testing environment (`APP_ROLE=all`, a test database in `storage/app/testing.sqlite`). A test that depends on a setting sets it itself with `.with_env(..)`.

## For developers

**Running them**

```sh
cargo test                        # everything
cargo test comments               # by name
cargo test --test modules         # only the installed modules' tests
cargo test --test modules reviews # one module
```

On Windows a running `npm run dev` locks `target/debug`, so build tests elsewhere: `cargo test --target-dir target/test`, or set `CARGO_TARGET_DIR=target/test`.

**Where they go.** Core tests are files in `tests/`. A module's tests are `modules/<name>/tests/mod.rs`, compiled into the `modules` test crate while the module is installed. Name a test after the business rule it proves (`comments_1_…` proves COMMENTS-1), so `grep -rn comments_1 tests modules` finds it.

**A feature test.** `#[laravel::test]` hands you an `Application`. Use factories for data, `acting_as` to sign in, and `assert_inertia()` to check the page and its props. This is the comments module's first test, shortened ([modules/comments/tests/mod.rs](../../modules/comments/tests/mod.rs)):

```rust
use app::models::{Page, User};
use app::modules::comments::mail::NewCommentEmail;
use app::modules::comments::models::Comment;
use app::testing::staff_with;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn comments_1_guests_comment_and_moderators_hear_about_it(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let moderator = staff_with(&["admin.access", "comments.moderate"]).await?;
    let post = Page::factory().published().post().create().await?;

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .equals("sections.comments.pageId", post.id);

    app.post("/comments")
        .json(guest_comment(&post, "Nice *post*.")) // the file's helper: name, email, body, form token
        .await
        .assert_redirect();

    let comment = Comment::query().first().await?.expect("it was kept");
    assert_eq!(comment.status, "pending");
    mail.assert_queued_where::<NewCommentEmail>(|queued| queued.has_to(&moderator.email));

    Ok(())
}
```

**Helpers in `app::testing`** ([src/testing.rs](../../src/testing.rs), [app/lib.rs](../../app/lib.rs)):

| Helper | What it gives you |
| --- | --- |
| `configure()` | The test application builder, with the site's modules installed. Add `.with_env(..)` / `.with_envs([..])` and `.create()` |
| `with_module("reviews", false)` | The builder with `REVIEWS_ENABLED=false` |
| `staff_with(&["admin.access", "reviews.manage"])` | A user with two-factor set up, in a new role holding exactly those permissions |
| `sudo()` | Session values for a password confirmed just now: `.with_session(sudo())` |
| `set_module_setting("comments", "approval", "all")` | Saves a module setting as if staff had |

User factory states: `User::factory().admin()`, `.editor()`, `.role(key)`, `.with_two_factor()`. Page factory states: `.published()`, `.post()`, `.trashed()`. Override fields with `create!(User::factory() { password: PASSWORD })`.

**A variant application.** Write a function returning an `Application` and name it in the attribute:

```rust
fn switched_off() -> Application {
    app::testing::with_module("webhooks", false).create()
}

#[laravel::test(app = switched_off)]
async fn webhooks_switched_off_send_nothing(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let queue = laravel::queue::fake();

    Page::factory().create().await?;

    queue.assert_nothing_pushed();
    app.get("/admin/webhooks").acting_as(&admin).await.assert_not_found();

    Ok(())
}
```

**Fakes**

| Fake | Asserts |
| --- | --- |
| `mail::fake()` | `queued::<T>()`, `assert_queued_where::<T>(…)` |
| `queue::fake()` | `assert_pushed_times::<T>(n)`, `assert_pushed_where::<T>(…)`, `assert_nothing_pushed()` |
| `broadcast::fake()` | `assert_broadcasted_where::<T>(…)`, with the event's `channels` and `payload` |
| `storage::fake("public")` | A disk in memory: `put`, `exists`, `assert_exists` |

Wrap image uploads in `queue::fake()`. Otherwise the job that makes every image size runs inline and the request times out. Test the job on its own with `app.job(..)` ([modules/media/tests/image_sizes.rs](../../modules/media/tests/image_sizes.rs)):

```rust
#[laravel::test]
async fn image_5_prepare_sizes_queues_every_image(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let editor = User::factory().editor().with_two_factor().create().await?;
    image("01one", 800).await?;
    image("01two", 2000).await?;

    app.post("/admin/media/sizes").acting_as(&editor).await.assert_redirect();
    queue.assert_pushed_times::<PrepareImageSizes>(2);

    Ok(())
}

// Elsewhere: run the job itself.
app.job(PrepareImageSizes { media: media.clone() }).await.assert_succeeded();
```

Routes behind [sudo mode](sudo-mode.md) need `.with_session(sudo())`. Forms with the honeypot need a token issued long enough ago: `honeypot::issue()?.token` plus `app.travel(3.seconds())`, as in [modules/magic_links/tests/mod.rs](../../modules/magic_links/tests/mod.rs).

Other checks: `app.assert_database_has("audit_logs", json!({ "event": "comment.approved" })).await`, `.assert_head().title(..)` for the server-rendered `<title>`, and `.assert_forbidden()`, `.assert_not_found()`, `.assert_too_many_requests()`.

**AI tools** are called directly, without HTTP. The last argument to `call` before the name says whether the connection may change things:

```rust
let analyst = app::testing::staff_with(&["admin.access", "analytics.view"]).await?;
let summary = app::tools::call(&analyst, &laravel::config(), false, "analytics_summary", json!({}))
    .await
    .unwrap();
```

**Browser tests** live in `e2e/` and run against the production build. Stop `npm run dev` first:

```sh
npm run build:ssr
npx playwright install chromium   # once
npm run test:e2e
```

Every browser test fails on a console error, so CSP violations and hydration mismatches can't slip through. Add one for anything that only breaks in the browser.

## Limits and gotchas

- Don't rely on `.env`. A test that needs `EXAMPLES_ENABLED` or any other flag sets it with `.with_env`.
- Test the app's behaviour, not the framework's.
- A module needs at least one test with it on and one with `with_module(name, false)` showing its routes answer `404`, and, if it stores anything about people, a test of `personal_data` and `forget` ([The module API](../module-api.md#writing-a-module)).
- New audit entry descriptions need a Japanese pattern and a line in `tests/kernel/audit_translations.rs`.

## See also

- [Testing](../testing.md), [Local CI and the pre-push hook](local-ci.md), [Business rules](../business-rules.md), [Events and listeners](events-and-listeners.md)
- [src/testing.rs](../../src/testing.rs), [modules/comments/tests/mod.rs](../../modules/comments/tests/mod.rs), [modules/webhooks/tests/mod.rs](../../modules/webhooks/tests/mod.rs), [e2e/](../../e2e)
