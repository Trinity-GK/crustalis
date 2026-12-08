use app::models::User;
use app::support::honeypot;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

fn app_without_registration() -> Application {
    app::testing::configure()
        .with_env("REGISTRATION_ENABLED", "false")
        .create()
}

#[laravel::test]
async fn auth_1_guests_are_redirected_to_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
    app.get("/admin").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn auth_1_users_can_log_in_and_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn auth_2_wrong_credentials_get_one_generic_message(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    for email in [user.email.as_str(), "nobody@example.com"] {
        app.post("/login")
            .form([("email", email), ("password", "wrong-password")])
            .await
            .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
            .assert_guest();
    }

    Ok(())
}

#[laravel::test]
async fn auth_3_login_is_throttled_after_repeated_failures(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn auth_3_guesses_from_many_addresses_add_up_per_account(app: Application) -> laravel::Result<()> {
    use app::http::handlers::sessions::ACCOUNT_LIMIT;

    let user = create!(User::factory() { password: PASSWORD }).await?;

    // Wrong passwords for this account from all over the internet, a few per address.
    for _ in 0..30 {
        laravel::rate_limit::hit(&format!("login:{}", user.email), ACCOUNT_LIMIT).await?;
    }

    app.post("/login")
        .form([("email", user.email.to_uppercase().as_str()), ("password", PASSWORD)])
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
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

#[laravel::test]
async fn auth_6_profile_changes_require_the_current_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    app.put("/settings/profile")
        .acting_as(&user)
        .form([
            ("name", "New Name"),
            ("email", user.email.as_str()),
            ("current_password", "nope"),
        ])
        .await
        .assert_invalid(&["current_password"]);

    app.put("/settings/profile")
        .acting_as(&user)
        .form([
            ("name", "New Name"),
            ("email", user.email.as_str()),
            ("current_password", PASSWORD),
        ])
        .await
        .assert_redirect();

    app.assert_database_has("users", json!({ "id": user.id, "name": "New Name" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn auth_7_changing_password_signs_out_other_sessions(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    let other_device = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    app.get("/dashboard").with_cookies_from(&other_device).await.assert_ok();

    let this_device = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    app.put("/settings/password")
        .with_cookies_from(&this_device)
        .form([
            ("current_password", PASSWORD),
            ("password", "Another-Horse-43"),
            ("password_confirmation", "Another-Horse-43"),
        ])
        .await
        .assert_redirect();

    app.get("/dashboard")
        .with_cookies_from(&other_device)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn auth_8_suspended_users_cannot_log_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().suspended() { password: PASSWORD }).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await
        .assert_invalid_messages(&[("email", "suspended")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn auth_8_suspended_users_are_signed_out_of_existing_sessions(app: Application) -> laravel::Result<()> {
    let user = User::factory().suspended().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login");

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
async fn auth_10_reset_links_do_not_reveal_accounts(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = honeypot::issue()?.token;
    app.travel(3.seconds());

    for email in [user.email.as_str(), "nobody@example.com"] {
        app.post("/forgot-password")
            .form([("email", email), ("form_token", token.as_str())])
            .await
            .assert_redirect()
            .assert_session_has("status", "If that email has an account, we've sent it a reset link.");
    }

    Ok(())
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
async fn bot_2_reset_requests_from_bots_look_successful_but_send_nothing(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect()
        .assert_session_has("status", "If that email has an account, we've sent it a reset link.");

    assert!(mail.queued::<app::mail::ResetPasswordEmail>().is_empty());

    Ok(())
}
