//! Signing in with a one-time link sent by email.

use app::modules::magic_links::mail::MagicLinkEmail;
use app::models::User;
use app::support::honeypot;
use laravel::testing::prelude::*;

const ADMIN_URL: &str = "https://admin.example.test";

/// Asks for a link for `email` the way the form does, and returns the path of the link sent, if any.
async fn request_link(app: &Application, email: &str) -> laravel::Result<Option<String>> {
    Ok(link_sent(app, email, None).await?.map(|url| url[url.find("/login/link/").unwrap()..].to_owned()))
}

/// Asks for a link for `email` on `host`, if given, and returns the whole address the email links to.
async fn link_sent(app: &Application, email: &str, host: Option<&str>) -> laravel::Result<Option<String>> {
    let mail = laravel::mail::fake();
    let token = honeypot::issue()?.token;
    app.travel(3.seconds());

    let mut request = app.post("/login/link").form([("email", email), ("form_token", token.as_str())]);
    if let Some(host) = host {
        request = request.header("host", host);
    }
    request
        .await
        .assert_redirect()
        .assert_session_has("status", "If that email has an account, we've sent it a sign-in link.");

    Ok(mail.queued::<MagicLinkEmail>().first().map(|email| email.mailable().url.clone()))
}

#[cfg(module = "admin")]
fn admin_service() -> Application {
    app::testing::configure().with_envs([("APP_ROLE", "admin"), ("ADMIN_URL", ADMIN_URL)]).create()
}

fn both_services() -> Application {
    app::testing::configure().with_envs([("APP_ROLE", "all"), ("ADMIN_URL", ADMIN_URL)]).create()
}

#[laravel::test]
async fn link_1_a_link_signs_in_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let link = request_link(&app, &user.email).await?.expect("a link was sent");

    // Opening it (as a mail scanner would) doesn't use it up.
    app.get(&link).await.assert_ok().assert_guest();
    app.get(&link).await.assert_ok();

    app.post(&link)
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);
    app.post(&link).await.assert_redirect_to("/login/link").assert_guest();

    Ok(())
}

#[laravel::test]
async fn link_2_unknown_and_suspended_addresses_get_the_same_answer_and_no_link(
    app: Application,
) -> laravel::Result<()> {
    assert!(request_link(&app, "nobody@example.com").await?.is_none());

    let suspended = User::factory().suspended().create().await?;
    assert!(request_link(&app, &suspended.email).await?.is_none());

    app.post("/login/link/not-a-real-token")
        .await
        .assert_redirect_to("/login/link")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn link_3_two_factor_still_applies(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_two_factor().create().await?;
    let link = request_link(&app, &user.email).await?.unwrap();

    app.post(&link)
        .await
        .assert_redirect_to("/two-factor-challenge")
        .assert_guest();

    Ok(())
}

/// LINK-4: like a reset link, a sign-in link takes back an account someone else made with the
/// address and never confirmed: their password and sessions stop working.
#[laravel::test]
async fn link_4_a_link_takes_back_an_unconfirmed_account(app: Application) -> laravel::Result<()> {
    let squatted = User::factory().unverified().create().await?;
    let squatter = app
        .post("/login")
        .form([("email", squatted.email.as_str()), ("password", "password")])
        .await;
    squatter.assert_authenticated_as(&squatted);

    let link = request_link(&app, &squatted.email).await?.expect("a link was sent");
    app.post(&link).await.assert_authenticated_as(&squatted);

    let owner = squatted.fresh().await?.unwrap();
    assert!(owner.email_verified_at.is_some());
    app.get("/dashboard")
        .with_cookies_from(&squatter)
        .await
        .assert_redirect_to("/login");
    app.post("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await
        .assert_guest();

    Ok(())
}

/// A link belongs to the address it went to: once the account's email changes, it signs no one in.
#[laravel::test]
async fn link_5_a_link_stops_working_when_the_email_changes(app: Application) -> laravel::Result<()> {
    let mut user = User::factory().create().await?;
    let link = request_link(&app, &user.email).await?.expect("a link was sent");
    laravel::model::update!(user { email: "someone-else@example.com" }).await?;

    app.post(&link).await.assert_redirect_to("/login/link").assert_guest();

    Ok(())
}

/// A link asked for on the admin signs in to the admin, not the public site, whatever `Host` the
/// request claimed.
#[cfg(module = "admin")]
#[laravel::test(app = admin_service)]
async fn link_6_the_admin_sends_links_to_the_admin(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for host in [None, Some("evil.example")] {
        let url = link_sent(&app, &user.email, host).await?.expect("a link was sent");
        assert!(url.starts_with(&format!("{ADMIN_URL}/login/link/")), "{url}");
    }

    Ok(())
}

/// One process serving both sends the link to where it was asked for: the admin's address on the
/// admin's host, the site's anywhere else.
#[laravel::test(app = both_services)]
async fn link_7_one_process_sends_links_where_they_were_asked_for(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let url = link_sent(&app, &user.email, Some("admin.example.test")).await?.expect("a link was sent");
    assert!(url.starts_with(&format!("{ADMIN_URL}/login/link/")), "{url}");

    for host in [None, Some("evil.example")] {
        let url = link_sent(&app, &user.email, host).await?.expect("a link was sent");
        assert!(url.starts_with(&format!("{}/login/link/", app::support::seo::site_base())), "{url}");
    }

    Ok(())
}
