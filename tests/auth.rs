use app::mail::ResetPasswordEmail;
use app::models::{Passkey, User};
use app::support::honeypot;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

fn app_without_email_verification() -> Application {
    app::testing::configure()
        .with_env("REQUIRE_EMAIL_VERIFICATION", "false")
        .create()
}

fn app_checking_breached_passwords() -> Application {
    app::testing::configure()
        .with_env("PASSWORD_BREACH_CHECK", "true")
        .create()
}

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

#[laravel::test]
async fn auth_11_staff_confirm_their_email_before_the_admin_panel(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().unverified().create().await?;

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_redirect_to("/verify-email");
    app.get("/admin/pages")
        .acting_as(&editor)
        .header("accept", "application/json")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = app_without_email_verification)]
async fn auth_11_verification_can_be_switched_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.get("/dashboard").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn auth_12_a_new_email_is_confirmed_again_and_the_old_one_is_told(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let user = create!(User::factory() { email: "old@example.com", password: PASSWORD }).await?;

    app.put("/settings/profile")
        .acting_as(&user)
        .form([
            ("name", user.name.as_str()),
            ("email", "new@example.com"),
            ("current_password", PASSWORD),
        ])
        .await
        .assert_redirect();

    let user = user.fresh().await?.unwrap();
    assert!(user.email_verified_at.is_none());
    mail.assert_queued_where::<app::mail::VerifyEmailEmail>(|email| email.has_to("new@example.com"));
    mail.assert_queued_where::<app::mail::EmailChangedEmail>(|email| {
        email.has_to("old@example.com") && email.mailable().new_email == "new@example.com"
    });
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");

    // Saving the profile without a new address changes nothing about verification.
    let verified = create!(User::factory() { password: PASSWORD }).await?;
    app.put("/settings/profile")
        .acting_as(&verified)
        .form([
            ("name", "Renamed"),
            ("email", verified.email.as_str()),
            ("current_password", PASSWORD),
        ])
        .await
        .assert_redirect();
    assert!(verified.fresh().await?.unwrap().email_verified_at.is_some());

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

/// The owner of an address taking back an account someone else made with it, by a reset link:
/// whatever that person set up goes with their password.
#[laravel::test]
async fn auth_8_a_reset_link_takes_back_an_unconfirmed_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let squatted = create!(User::factory().unverified() { email: "owner@example.com", password: PASSWORD }).await?;
    create!(Passkey {
        user_id: squatted.id,
        name: "Squatter's laptop",
        credential_id: laravel::str::random(32),
        user_handle: "00".repeat(64),
        static_state: "00",
        dynamic_state: "00000000000000",
    })
    .await?;

    let token = honeypot::issue()?.token;
    app.travel(3.seconds());
    app.post("/forgot-password")
        .form([("email", "owner@example.com"), ("form_token", token.as_str())])
        .await
        .assert_redirect();
    let link = std::cell::RefCell::new(String::new());
    mail.assert_queued_where::<ResetPasswordEmail>(|email| {
        link.replace(email.mailable().url.clone());
        true
    });
    let link = link.into_inner();
    let token = link
        .split("/reset-password/")
        .nth(1)
        .unwrap()
        .split('?')
        .next()
        .unwrap()
        .to_owned();

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", "owner@example.com"),
            ("password", "Another-Horse-77"),
            ("password_confirmation", "Another-Horse-77"),
        ])
        .await
        .assert_redirect();

    let owner = squatted.fresh().await?.unwrap();
    assert!(owner.email_verified_at.is_some());
    assert_eq!(Passkey::query().filter(Passkey::user_id.eq(owner.id)).count().await?, 0);
    app.post("/login")
        .form([("email", "owner@example.com"), ("password", "Another-Horse-77")])
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

/// A reset link points at the site's own address, whatever `Host` the request claimed.
#[laravel::test]
async fn auth_10_reset_links_ignore_a_forged_host(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let user = User::factory().create().await?;
    let token = honeypot::issue()?.token;
    app.travel(3.seconds());

    app.post("/forgot-password")
        .header("host", "evil.example")
        .form([("email", user.email.as_str()), ("form_token", token.as_str())])
        .await
        .assert_redirect();

    let sent = mail.queued::<app::mail::ResetPasswordEmail>();
    let url = &sent.first().expect("a link was sent").mailable().url;
    assert!(!url.contains("evil.example"), "{url}");
    assert!(url.starts_with(&app::support::seo::site_base()), "{url}");

    Ok(())
}
