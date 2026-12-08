//! The optional Turnstile check on sign-up and the contact form.

use app::models::{ContactMessage, User};
use laravel::http::client;
use laravel::testing::prelude::*;

fn app_with_turnstile() -> Application {
    app::testing::configure()
        .with_env("TURNSTILE_SITE_KEY", "site-key")
        .with_env("TURNSTILE_SECRET_KEY", "secret-key")
        .with_env("APP_DEBUG", "false")
        .create()
}

fn form_token() -> String {
    let issued = laravel::now().timestamp().as_second() - 10;
    laravel::crypt::encrypt_string(&issued.to_string()).unwrap()
}

fn message(captcha: &str) -> serde_json::Value {
    json!({
        "name": "Ada",
        "email": "ada@example.com",
        "message": "Hello, I'd like a quote.",
        "website": "",
        "form_token": form_token(),
        "captcha": captcha,
    })
}

fn sign_up(captcha: &str) -> serde_json::Value {
    json!({
        "name": "Ada",
        "email": "ada@example.com",
        "password": "Correct-Horse-42",
        "password_confirmation": "Correct-Horse-42",
        "website": "",
        "form_token": form_token(),
        "captcha": captcha,
    })
}

#[laravel::test]
async fn captcha_1_off_without_keys(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    app.get("/contact")
        .await
        .assert_inertia()
        .component("Contact")
        .equals("turnstile", serde_json::Value::Null);
    app.post("/contact")
        .header("referer", "/contact")
        .json(message(""))
        .await
        .assert_redirect_to("/contact");

    assert_eq!(ContactMessage::query().count().await?, 1);
    http.assert_nothing_sent();
    Ok(())
}

#[laravel::test(app = app_with_turnstile)]
async fn captcha_2_forms_need_a_passing_check(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "challenges.cloudflare.com/turnstile/v0/siteverify",
        |request: &client::Request| match request.data()["response"].as_str() {
            Some("good-token") => json!({ "success": true }),
            _ => json!({ "success": false, "error-codes": ["invalid-input-response"] }),
        },
    );

    app.get("/contact")
        .await
        .assert_inertia()
        .equals("turnstile", "site-key");
    app.get("/register")
        .await
        .assert_inertia()
        .equals("turnstile", "site-key");

    app.post("/contact")
        .header("referer", "/contact")
        .json(message(""))
        .await
        .assert_invalid(&["captcha"]);
    app.post("/contact")
        .json(message("bad-token"))
        .await
        .assert_invalid(&["captcha"]);
    app.post("/register")
        .json(sign_up("bad-token"))
        .await
        .assert_invalid(&["captcha"]);
    assert_eq!(ContactMessage::query().count().await?, 0);
    assert_eq!(User::query().count().await?, 0);

    app.post("/contact")
        .header("referer", "/contact")
        .json(message("good-token"))
        .await
        .assert_redirect_to("/contact");
    app.post("/register")
        .json(sign_up("good-token"))
        .await
        .assert_redirect();
    assert_eq!(ContactMessage::query().count().await?, 1);
    assert_eq!(User::query().count().await?, 1);

    http.assert_sent(|request| request.data()["secret"] == "secret-key");
    Ok(())
}

#[laravel::test(app = app_with_turnstile)]
async fn captcha_3_an_outage_turns_the_form_away(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("challenges.cloudflare.com/*", client::failed_connection());

    app.post("/contact")
        .header("referer", "/contact")
        .json(message("good-token"))
        .await
        .assert_invalid(&["captcha"]);
    assert_eq!(ContactMessage::query().count().await?, 0);
    Ok(())
}

#[laravel::test(app = app_with_turnstile)]
async fn captcha_4_the_site_allows_the_turnstile_frame(app: Application) {
    app.get("/contact").await.assert_header_contains(
        "content-security-policy",
        "frame-src https://challenges.cloudflare.com;",
    );
}
