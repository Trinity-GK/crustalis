//! Regressions for the security review: each test names the finding it guards.

use app::http::handlers::two_factor_challenges::DAILY_LIMIT;
use app::mail::TwoFactorAlertEmail;
use app::models::{AuditLog, Role, User};
use app::testing::sudo;
use laravel::model::{create, update};
use laravel::rate_limit;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

async fn admin() -> laravel::Result<User> {
    create!(User::factory().admin().with_two_factor() { password: PASSWORD }).await
}

// --- SUDO-3: the Precognition header doesn't skip the password check ------------------------------

#[laravel::test]
async fn sudo_3_live_validation_cannot_stand_in_for_the_password(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let target = User::factory().create().await?;

    app.delete(format!("/admin/users/{}", target.id))
        .acting_as(&admin)
        .header("precognition", "true")
        .await
        .assert_no_content()
        .assert_header("precognition-success", "true");
    assert!(User::find(target.id).await?.is_some(), "the handler must not run");

    app.post("/admin/system/backups")
        .acting_as(&admin)
        .header("precognition", "true")
        .await
        .assert_no_content();

    // With a fresh confirmation, live validation on a protected form still works...
    app.put(format!("/admin/users/{}", target.id))
        .acting_as(&admin)
        .with_session(sudo())
        .header("precognition", "true")
        .header("precognition-validate-only", "email")
        .json(json!({ "name": "x", "email": "not-an-email", "role": "user" }))
        .await
        .assert_unprocessable();

    Ok(())
}

// --- PERM-4: role edits can't escalate -------------------------------------------------------------

async fn lead() -> laravel::Result<User> {
    create!(Role {
        key: "lead",
        name: "Lead",
        permissions: r#"["admin.access","roles.manage","audit.view"]"#,
    })
    .await?;
    create!(Role {
        key: "writer",
        name: "Writer",
        permissions: r#"["admin.access","audit.view"]"#,
    })
    .await?;

    User::factory().role("lead").with_two_factor().create().await
}

fn role_form(key: &str, permissions: &[&str]) -> serde_json::Value {
    json!({ "name": key, "key": key, "permissions": permissions })
}

#[laravel::test]
async fn perm_4_role_managers_cannot_grant_what_they_lack(app: Application) -> laravel::Result<()> {
    let lead = lead().await?;
    let own = Role::first_where(Role::key.eq("lead")).await?.unwrap();
    let user_role = Role::first_where(Role::key.eq("user")).await?.unwrap();
    let writer = Role::first_where(Role::key.eq("writer")).await?.unwrap();

    // Their own role, and the built-in role every sign-up holds, are off limits...
    for role in [&own, &user_role] {
        app.put(format!("/admin/roles/{}", role.id))
            .acting_as(&lead)
            .with_session(sudo())
            .json(role_form(&role.key, &["admin.access", "system.manage"]))
            .await
            .assert_forbidden();
    }

    // ...and no role gets a permission they don't hold.
    app.put(format!("/admin/roles/{}", writer.id))
        .acting_as(&lead)
        .with_session(sudo())
        .json(role_form("writer", &["admin.access", "system.manage"]))
        .await
        .assert_invalid(&["permissions"]);

    app.post("/admin/roles")
        .acting_as(&lead)
        .with_session(sudo())
        .json(role_form("backdoor", &["system.manage"]))
        .await
        .assert_invalid(&["permissions"]);

    app.post("/admin/roles")
        .acting_as(&lead)
        .with_session(sudo())
        .json(role_form("reader", &["audit.view"]))
        .await
        .assert_redirect();

    assert!(
        Role::first_where(Role::key.eq("user"))
            .await?
            .unwrap()
            .permission_set()
            .is_empty()
    );

    Ok(())
}

#[laravel::test]
async fn perm_5_renaming_a_role_keeps_its_users(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    lead().await?;
    let role = Role::first_where(Role::key.eq("writer")).await?.unwrap();
    let member = User::factory().role("writer").create().await?;

    app.put(format!("/admin/roles/{}", role.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(role_form("author", &["admin.access", "audit.view"]))
        .await
        .assert_redirect();

    assert_eq!(User::find(member.id).await?.unwrap().role, "author");

    Ok(())
}

/// A removed module's permission stays in the roles that hold it, even when they're edited
/// meanwhile, so adding the module back (or upgrading without it for a while) loses no grants.
#[laravel::test]
async fn perm_6_editing_a_role_keeps_unknown_permissions(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let role = create!(Role {
        key: "support",
        name: "Support",
        permissions: r#"["admin.access","audit.view","gone_module.manage"]"#,
    })
    .await?;

    app.put(format!("/admin/roles/{}", role.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(role_form("support", &["admin.access"]))
        .await
        .assert_redirect();

    let stored = role.fresh().await?.unwrap().permissions;
    assert!(stored.contains("gone_module.manage"), "{stored}");
    assert!(!stored.contains("audit.view"), "{stored}");

    Ok(())
}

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

#[laravel::test]
async fn imp_3_suspending_the_admin_ends_their_impersonation(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = User::factory().create().await?;

    let issued = app
        .post(format!("/admin/users/{}/impersonate", customer.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await;
    let location = issued
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_owned();
    let path = location[location.find("/impersonate/").unwrap()..].to_owned();

    let entered = app.get(&path).await;
    app.get("/dashboard").with_cookies_from(&entered).await.assert_ok();

    let mut admin = admin;
    update!(admin {
        suspended_at: laravel::now()
    })
    .await?;

    app.get("/dashboard")
        .with_cookies_from(&entered)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn imp_5_impersonation_ends_after_its_time_limit(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = User::factory().create().await?;

    let issued = app
        .post(format!("/admin/users/{}/impersonate", customer.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await;
    let location = issued
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_owned();
    let path = location[location.find("/impersonate/").unwrap()..].to_owned();

    let entered = app.get(&path).await;
    app.travel(59.minutes());
    app.get("/dashboard").with_cookies_from(&entered).await.assert_ok();

    app.travel(2.minutes());
    app.get("/dashboard")
        .with_cookies_from(&entered)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}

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

    app.get("/settings/profile")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("links", |links: serde_json::Value| links["admin"].is_string());

    Ok(())
}

// --- API-2: a new password revokes API tokens -----------------------------------------------------

#[laravel::test]
async fn perm_4_the_roles_list_offers_only_editable_roles(app: Application) -> laravel::Result<()> {
    let lead = lead().await?;

    app.get("/admin/roles")
        .acting_as(&lead)
        .await
        .assert_inertia()
        .satisfies("roles", |roles: Vec<serde_json::Value>| {
            let editable = |key: &str| roles.iter().find(|r| r["key"] == key).map(|r| r["canEdit"] == true);
            editable("lead") == Some(false) && editable("user") == Some(false) && editable("writer") == Some(true)
        });

    Ok(())
}

#[laravel::test]
async fn imp_4_ending_an_impersonation_keeps_the_customer_signed_in_elsewhere(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = User::factory().create().await?;
    let token = |user: &User| user.remember_token.as_ref().map(|token| token.0.clone());
    let before = token(&User::find_or_fail(customer.id).await?);

    let issued = app
        .post(format!("/admin/users/{}/impersonate", customer.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await;
    let location = issued
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_owned();
    let entered = app.get(&location[location.find("/impersonate/").unwrap()..]).await;

    app.post("/impersonate/stop")
        .with_cookies_from(&entered)
        .await
        .assert_guest();

    assert_eq!(token(&User::find_or_fail(customer.id).await?), before);

    Ok(())
}

#[laravel::test]
async fn imp_4_only_an_impersonated_session_can_stop_impersonating(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    // Answering would tell any customer where the admin panel lives.
    app.post("/impersonate/stop")
        .acting_as(&customer)
        .await
        .assert_not_found();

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

/// Signing out while viewing the site as a customer ends the impersonation: the customer's own
/// devices stay signed in, and the audit log shows it stopped.
#[laravel::test]
async fn imp_6_signing_out_ends_the_impersonation_only(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = User::factory().create().await?;
    let remembered = customer.remember_token.clone();

    let issued = app
        .post(format!("/admin/users/{}/impersonate", customer.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await;
    let location = issued.header("location").unwrap().to_owned();
    let path = location[location.find("/impersonate/").unwrap()..].to_owned();
    let entered = app.get(&path).await;

    app.post("/logout")
        .with_cookies_from(&entered)
        .await
        .assert_redirect_to("/");
    app.get("/dashboard")
        .with_cookies_from(&entered)
        .await
        .assert_redirect_to("/login");
    assert_eq!(customer.fresh().await?.unwrap().remember_token, remembered);
    assert!(
        AuditLog::query()
            .filter(AuditLog::event.eq("impersonation.stopped"))
            .exists()
            .await?
    );

    Ok(())
}
