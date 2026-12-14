//! Staff viewing the site as a customer (IMP-1 to IMP-6).

use app::models::{AuditLog, User};
use app::testing::sudo;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

async fn admin() -> laravel::Result<User> {
    create!(User::factory().admin().with_two_factor() { password: PASSWORD }).await
}

#[laravel::test]
async fn imp_1_admins_can_view_the_site_as_a_customer(app: Application) -> laravel::Result<()> {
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
    let start = location
        .find("/impersonate/")
        .expect("redirects to the site's impersonation link");
    let path = location[start..].to_owned();

    let entered = app.get(&path).await;
    entered
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&customer);

    app.get(&path).await.assert_not_found();

    app.get("/settings/password")
        .with_cookies_from(&entered)
        .await
        .assert_forbidden();

    app.post("/impersonate/stop")
        .with_cookies_from(&entered)
        .await
        .assert_guest();

    app.assert_database_has(
        "audit_logs",
        json!({ "event": "impersonation.started", "actor_id": admin.id }),
    )
    .await;
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "impersonation.stopped", "actor_id": admin.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn imp_2_staff_cannot_be_impersonated(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let editor = User::factory().editor().create().await?;

    app.post(format!("/admin/users/{}/impersonate", editor.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_forbidden();

    Ok(())
}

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
