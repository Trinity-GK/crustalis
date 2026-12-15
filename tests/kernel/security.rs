//! Regressions for the security review: each test names the finding it guards.

use app::http::handlers::two_factor_challenges::{DAILY_LIMIT, DAILY_WRONG_CODES};
use app::mail::TwoFactorAlertEmail;
use app::models::{AuditLog, User};
use app::support::one_time;
use laravel::model::create;
use laravel::rate_limit;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

async fn admin() -> laravel::Result<User> {
    create!(User::factory().admin().with_two_factor() { password: PASSWORD }).await
}

// --- SUDO-3: the Precognition header doesn't skip the password check ------------------------------

// --- PERM-4: role edits can't escalate -------------------------------------------------------------

// --- HTTP-1: client IPs behind a trusted proxy ---------------------------------------------------

async fn failed_login_ip(app: &Application) -> laravel::Result<Option<String>> {
    app.post("/login")
        .with_ip([10, 0, 0, 5])
        .header("x-forwarded-for", "203.0.113.9")
        .form([("email", "nobody@example.com"), ("password", "wrong-password")])
        .await;

    Ok(AuditLog::first_where(AuditLog::event.eq("auth.failed"))
        .await?
        .and_then(|log| log.ip_address))
}

#[laravel::test]
async fn http_1_forwarded_ips_count_only_from_trusted_proxies(app: Application) -> laravel::Result<()> {
    assert_eq!(failed_login_ip(&app).await?.as_deref(), Some("10.0.0.5"));

    Ok(())
}

fn behind_proxy() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "10.0.0.0/8")
        .create()
}

#[laravel::test(app = behind_proxy)]
async fn http_1_a_trusted_proxy_reports_the_visitors_ip(app: Application) -> laravel::Result<()> {
    assert_eq!(failed_login_ip(&app).await?.as_deref(), Some("203.0.113.9"));

    Ok(())
}

// --- IMP-3: impersonation ends with the admin's rights --------------------------------------------

// --- 2FA-11: slow guessing is capped per day and the owner is told --------------------------------

#[laravel::test]
async fn two_fa_11_wrong_codes_are_capped_per_day(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let user = create!(User::factory().with_two_factor() { password: PASSWORD }).await?;

    let key = format!("two-factor-day:{}", user.id);
    for _ in 0..(DAILY_WRONG_CODES - 1) {
        rate_limit::hit(&key, DAILY_LIMIT).await?;
    }

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"]);

    mail.assert_queued_where::<TwoFactorAlertEmail>(|email| email.has_to(&user.email));

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", "000000")])
        .await
        .assert_status(429);

    Ok(())
}

// --- SVC-5: the admin panel's address isn't public ------------------------------------------------

#[laravel::test]
async fn svc_5_visitors_are_not_told_the_admin_address(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.get("/login").await.assert_inertia().equals("links.admin", "");

    app.get("/dashboard")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("links", |links: serde_json::Value| links["admin"].is_string());

    Ok(())
}

// --- API-2: a new password revokes API tokens -----------------------------------------------------

// --- ONCE-1: a one-time value works once, even for requests sent at the same moment ---------------

#[laravel::test]
async fn once_1_only_one_of_many_requests_at_once_takes_a_one_time_value(_app: Application) -> laravel::Result<()> {
    laravel::cache::put("sign-in-link:abc", 42_u64, 60.seconds()).await?;

    let attempts = (0..8).map(|_| one_time::take::<u64>("sign-in-link:abc", 60));
    let taken: Vec<Option<u64>> = futures_util::future::try_join_all(attempts).await?;

    assert_eq!(taken.iter().flatten().collect::<Vec<_>>(), [&42]);
    assert_eq!(one_time::take::<u64>("sign-in-link:abc", 60).await?, None);

    Ok(())
}

// --- ZAP-90004: other sites can't load pages or JSON as resources ---------------------------------

#[laravel::test]
async fn zap_90004_only_public_files_may_be_loaded_cross_origin(app: Application) {
    app.get("/login")
        .await
        .assert_header("cross-origin-resource-policy", "same-origin");

    // A CDN or another site may load built assets and images, so they opt out, even when missing.
    for path in ["/build/assets/missing.js", "/img/999/large.avif", "/og/site.png"] {
        app.get(path)
            .await
            .assert_header("cross-origin-resource-policy", "cross-origin");
    }
}

// --- CSRF-1: an expired form goes back to its page; other cross-site posts are refused ------------

#[laravel::test]
async fn csrf_1_an_inertia_form_with_an_expired_token_goes_back(app: Application) -> laravel::Result<()> {
    app.post("/login")
        .header("sec-fetch-site", "cross-site")
        .header("x-inertia", "true")
        .header("referer", "/login")
        .form([("email", "nobody@example.com"), ("password", "wrong-password")])
        .await
        .assert_status(303)
        .assert_redirect_to("/login")
        .assert_session_has("status", "The page expired. Please try again.");

    Ok(())
}

#[laravel::test]
async fn csrf_1_a_cross_site_form_is_refused(app: Application) -> laravel::Result<()> {
    app.post("/login")
        .header("sec-fetch-site", "cross-site")
        .form([("email", "nobody@example.com"), ("password", "wrong-password")])
        .await
        .assert_status(403)
        .assert_header("x-csrf-error", "token-mismatch");

    Ok(())
}
