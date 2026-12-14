//! Signing up: the form's checks, turning it off, bot traps, the captcha and breached passwords.

use app::models::User;
use app::support::honeypot;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

fn app_without_registration() -> Application {
    app::testing::configure()
        .with_env("REGISTRATION_ENABLED", "false")
        .create()
}

fn app_checking_breached_passwords() -> Application {
    app::testing::configure()
        .with_env("PASSWORD_BREACH_CHECK", "true")
        .create()
}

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

fn sign_up(captcha: &str) -> serde_json::Value {
    json!({
        "name": "Ada",
        "email": "ada@example.com",
        "password": PASSWORD,
        "password_confirmation": PASSWORD,
        "website": "",
        "form_token": form_token(),
        "captcha": captcha,
    })
}

#[laravel::test]
async fn auth_4_passwords_must_be_strong(app: Application) {
    app.post("/register")
        .form([
            ("name", "Weak"),
            ("email", "weak@example.com"),
            ("password", "password"),
            ("password_confirmation", "password"),
        ])
        .await
        .assert_invalid(&["password"])
        .assert_guest();
}

#[laravel::test]
async fn auth_5_role_5_registration_lowercases_email_and_ignores_role(app: Application) -> laravel::Result<()> {
    let token = honeypot::issue()?.token;
    app.travel(3.seconds());

    app.post("/register")
        .form([
            ("name", "Mallory"),
            ("email", "Mallory@Example.com"),
            ("password", PASSWORD),
            ("password_confirmation", PASSWORD),
            ("role", "admin"),
            ("form_token", token.as_str()),
        ])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated();

    app.assert_database_has("users", json!({ "email": "mallory@example.com", "role": "user" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn auth_5_an_email_belongs_to_one_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/register")
        .form([
            ("name", "Copy"),
            ("email", user.email.to_uppercase().as_str()),
            ("password", PASSWORD),
            ("password_confirmation", PASSWORD),
        ])
        .await
        .assert_invalid(&["email"]);

    Ok(())
}

#[laravel::test(app = app_without_registration)]
async fn auth_9_registration_can_be_turned_off(app: Application) {
    app.get("/register").await.assert_not_found();

    app.post("/register")
        .form([
            ("name", "Late"),
            ("email", "late@example.com"),
            ("password", PASSWORD),
            ("password_confirmation", PASSWORD),
        ])
        .await
        .assert_not_found();

    app.assert_database_missing("users", json!({ "email": "late@example.com" }))
        .await;
}

#[laravel::test]
async fn bot_1_sign_ups_that_skip_the_form_are_refused(app: Application) -> laravel::Result<()> {
    let fresh = honeypot::issue()?.token;

    let attempts: [(&str, &str); 3] = [
        ("", ""),                                 // no token at all
        (fresh.as_str(), ""),                     // submitted instantly
        (fresh.as_str(), "https://spam.example"), // trap field filled
    ];

    for (index, (token, trap)) in attempts.into_iter().enumerate() {
        if index == 2 {
            app.travel(3.seconds());
        }

        app.post("/register")
            .form([
                ("name", "Bot"),
                ("email", "bot@example.com"),
                ("password", PASSWORD),
                ("password_confirmation", PASSWORD),
                ("form_token", token),
                ("website", trap),
            ])
            .await
            .assert_invalid(&["email"])
            .assert_guest();
    }

    app.assert_database_missing("users", json!({ "email": "bot@example.com" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn auth_11_new_accounts_confirm_their_email_before_using_it(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let token = honeypot::issue()?.token;
    app.travel(3.seconds());

    app.post("/register")
        .form([
            ("name", "Ada"),
            ("email", "ada@example.com"),
            ("password", PASSWORD),
            ("password_confirmation", PASSWORD),
            ("form_token", token.as_str()),
        ])
        .await
        .assert_redirect_to("/dashboard");

    let user = User::first_where(User::email.eq("ada@example.com")).await?.unwrap();
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");
    app.get("/verify-email").acting_as(&user).await.assert_ok();
    app.get("/settings/profile").acting_as(&user).await.assert_ok();

    let emails = mail.queued::<app::mail::VerifyEmailEmail>();
    assert_eq!(emails.len(), 1);
    assert!(emails[0].has_to("ada@example.com"));
    let link = emails[0].mailable().url.clone();

    // The link only works for its own account.
    let other = User::factory().unverified().create().await?;
    app.get(&link)
        .acting_as(&other)
        .await
        .assert_redirect_to("/verify-email");
    assert!(other.fresh().await?.unwrap().email_verified_at.is_none());

    app.get(&link).acting_as(&user).await.assert_redirect_to("/dashboard");
    let user = user.fresh().await?.unwrap();
    assert!(user.email_verified_at.is_some());
    app.get("/dashboard").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test(app = app_checking_breached_passwords)]
async fn auth_13_passwords_from_data_breaches_are_refused(app: Application) -> laravel::Result<()> {
    use laravel::http::client;

    let user = create!(User::factory() { password: PASSWORD }).await?;

    // The reply lists the new password's hash suffix as seen 42 times.
    let breached = "Breached-Password-1";
    let suffix = {
        use sha1::{Digest, Sha1};
        let hash: String = Sha1::digest(breached.as_bytes())
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect();
        hash[5..].to_owned()
    };
    let http = client::fake().with("api.pwnedpasswords.com/range/*", format!("{suffix}:42\r\nABCDEF:0"));

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", PASSWORD),
            ("password", breached),
            ("password_confirmation", breached),
        ])
        .await
        .assert_invalid(&["password"]);

    // Only the hash prefix leaves the server.
    http.assert_sent(|request| {
        request.url().contains("/range/") && !request.url().contains(breached) && !request.url().contains(&suffix)
    });

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", PASSWORD),
            ("password", "Never-Seen-Before-77"),
            ("password_confirmation", "Never-Seen-Before-77"),
        ])
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test(app = app_checking_breached_passwords)]
async fn auth_13_an_outage_never_blocks_a_password_change(app: Application) -> laravel::Result<()> {
    use laravel::http::client;

    let user = create!(User::factory() { password: PASSWORD }).await?;
    let _http = client::fake().with("api.pwnedpasswords.com/*", client::failed_connection());

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", PASSWORD),
            ("password", "Never-Seen-Before-77"),
            ("password_confirmation", "Never-Seen-Before-77"),
        ])
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn captcha_1_off_without_keys(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    app.get("/register")
        .await
        .assert_inertia()
        .equals("turnstile", serde_json::Value::Null);
    app.post("/register").json(sign_up("")).await.assert_redirect();

    assert_eq!(User::query().count().await?, 1);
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

    app.get("/register")
        .await
        .assert_inertia()
        .equals("turnstile", "site-key");
    app.post("/register")
        .json(sign_up("bad-token"))
        .await
        .assert_invalid(&["captcha"]);
    assert_eq!(User::query().count().await?, 0);

    app.post("/register")
        .json(sign_up("good-token"))
        .await
        .assert_redirect();
    assert_eq!(User::query().count().await?, 1);

    http.assert_sent(|request| request.data()["secret"] == "secret-key");
    Ok(())
}

#[laravel::test(app = app_with_turnstile)]
async fn captcha_3_an_outage_turns_the_form_away(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("challenges.cloudflare.com/*", client::failed_connection());

    app.post("/register")
        .json(sign_up("good-token"))
        .await
        .assert_invalid(&["captcha"]);
    assert_eq!(User::query().count().await?, 0);
    Ok(())
}
