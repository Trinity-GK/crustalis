//! Regressions for the security review: each test names the finding it guards.

use app::http::handlers::two_factor_challenges::DAILY_LIMIT;
use app::mail::TwoFactorAlertEmail;
use app::models::{AuditLog, User};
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
    for _ in 0..(DAILY_LIMIT.max() - 1) {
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

/// Someone holding a session can't guess the password by spreading tries over the forms that ask
/// for it: they share one hourly limit on top of their own.
#[laravel::test]
async fn sudo_4_password_forms_share_one_limit(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let forms: [(&str, &str, &str); 5] = [
        ("POST", "/confirm-password", "password"),
        ("PUT", "/settings/profile", "current_password"),
        ("PUT", "/settings/password", "current_password"),
        ("DELETE", "/settings/account", "password"),
        ("DELETE", "/settings/sessions", "current_password"),
    ];

    for (method, path, field) in forms {
        for _ in 0..6 {
            let request = match method {
                "POST" => app.post(path),
                "PUT" => app.put(path),
                _ => app.delete(path),
            };
            request
                .acting_as(&user)
                .json(serde_json::json!({ field: "wrong", "name": "Me", "email": user.email }))
                .await
                .assert_invalid(&[field]);
        }
    }
    app.post("/settings/two-factor")
        .acting_as(&user)
        .form([("current_password", "wrong")])
        .await
        .assert_status(429);

    Ok(())
}
