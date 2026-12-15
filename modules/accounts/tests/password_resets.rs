//! Resetting a forgotten password: links that reveal nothing, bots, forged hosts, and taking back an
//! account someone else made with your address.

use app::models::User;
use app::support::honeypot;
use cms_module_accounts::mail::ResetPasswordEmail;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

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
async fn bot_2_reset_requests_from_bots_look_successful_but_send_nothing(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect()
        .assert_session_has("status", "If that email has an account, we've sent it a reset link.");

    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    Ok(())
}

/// The owner of an address taking back an account someone else made with it, by a reset link:
/// whatever that person set up goes with their password.
#[laravel::test]
async fn auth_8_a_reset_link_takes_back_an_unconfirmed_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let squatted = create!(User::factory().unverified() { email: "owner@example.com", password: PASSWORD }).await?;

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

    let sent = mail.queued::<ResetPasswordEmail>();
    let url = &sent.first().expect("a link was sent").mailable().url;
    assert!(!url.contains("evil.example"), "{url}");
    assert!(url.starts_with(&app::support::seo::site_base()), "{url}");

    Ok(())
}

/// A reset asked for on the admin's sign-in page links to the admin, where the person was.
#[cfg(module = "admin")]
#[laravel::test(app = admin_service)]
async fn auth_11_the_admin_sends_reset_links_to_the_admin(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let user = User::factory().create().await?;
    let token = honeypot::issue()?.token;
    app.travel(3.seconds());

    app.post("/forgot-password")
        .header("host", "evil.example")
        .form([("email", user.email.as_str()), ("form_token", token.as_str())])
        .await
        .assert_redirect();

    let sent = mail.queued::<ResetPasswordEmail>();
    let url = &sent.first().expect("a link was sent").mailable().url;
    assert!(url.starts_with("https://admin.example.test/reset-password/"), "{url}");

    Ok(())
}

#[cfg(module = "admin")]
fn admin_service() -> Application {
    app::testing::configure()
        .with_envs([("APP_ROLE", "admin"), ("ADMIN_URL", "https://admin.example.test")])
        .create()
}

/// Visitors together get a few reset emails an hour sent to one address, so someone with many
/// addresses can't fill a stranger's inbox. Past that the form answers as usual and sends nothing.
#[laravel::test]
async fn auth_reset_emails_to_one_address_are_limited(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let user = User::factory().create().await?;
    let token = honeypot::issue()?.token;
    app.travel(3.seconds());

    for visitor in 1..=4u8 {
        // Apart enough for the framework's own minute between links to one account.
        app.travel(2.minutes());
        app.post("/forgot-password")
            .with_ip([198, 51, 100, visitor])
            .form([("email", user.email.as_str()), ("form_token", token.as_str())])
            .await
            .assert_redirect()
            .assert_session_has("status", "If that email has an account, we've sent it a reset link.");
    }

    assert_eq!(mail.queued::<ResetPasswordEmail>().len(), 3);

    Ok(())
}
