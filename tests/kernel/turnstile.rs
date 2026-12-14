//! The optional Turnstile check: the site's content security policy lets its frame load. The
//! accounts module tests it on sign-up and the contact module on its form.

use laravel::testing::prelude::*;

fn app_with_turnstile() -> Application {
    app::testing::configure()
        .with_env("TURNSTILE_SITE_KEY", "site-key")
        .with_env("TURNSTILE_SECRET_KEY", "secret-key")
        .with_env("APP_DEBUG", "false")
        .create()
}

#[laravel::test(app = app_with_turnstile)]
async fn captcha_4_the_site_allows_the_turnstile_frame(app: Application) {
    app.get("/login").await.assert_header_contains(
        "content-security-policy",
        "frame-src https://challenges.cloudflare.com;",
    );
}
