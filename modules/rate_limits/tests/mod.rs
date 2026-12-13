//! Rate limits staff set on the site's addresses (docs/features/rate-limits.md).

use app::models::User;
#[cfg(module = "pages")]
use cms_module_pages::models::Page;
use app::modules::rate_limits::models::RateLimit;
use app::testing::{staff_with, with_module};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn manager() -> laravel::Result<User> {
    staff_with(&["admin.access", "rate_limits.manage"]).await
}

fn rule(path: &str, method: &str, max: i64, per: &str) -> serde_json::Value {
    json!({ "path": path, "method": method, "max_requests": max, "per": per, "note": "Busy page" })
}

#[cfg(module = "pages")]
#[laravel::test]
async fn rate_limits_1_visitors_over_a_limit_are_turned_away_until_it_frees_up(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    let staff = manager().await?;

    app.post("/admin/rate-limits")
        .acting_as(&staff)
        .json(rule("/pages/about", "any", 2, "minute"))
        .await
        .assert_redirect();

    app.get("/pages/about").await.assert_ok();
    app.get("/pages/about?utm=x").await.assert_ok();
    app.get("/pages/about")
        .await
        .assert_status(429)
        .assert_header_present("retry-after");
    // Every visitor is counted on their own.
    app.get("/pages/about").with_ip([203, 0, 113, 7]).await.assert_ok();

    app.travel(1.minutes());
    app.get("/pages/about").await.assert_ok();

    app.assert_database_has(
        "audit_logs",
        json!({ "event": "rate_limit.created", "actor_id": staff.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn rate_limits_2_the_screen_needs_the_modules_permission(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    app.get("/admin/rate-limits")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/rate_limits/Index");
    app.get("/admin/rate-limits").await.assert_redirect_to("/login");
    app.get("/admin/rate-limits").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/rate-limits").acting_as(&customer).await.assert_forbidden();
    app.post("/admin/rate-limits")
        .acting_as(&editor)
        .json(rule("/contact", "any", 5, "minute"))
        .await
        .assert_forbidden();

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test]
async fn rate_limits_3_the_most_specific_limit_applies_to_its_requests(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    create!(Page::factory().published() { title: "Team", slug: "team" }).await?;
    create!(RateLimit { path: "/pages/*", method: "any", max_requests: 1i64, per: "hour" }).await?;
    create!(RateLimit { path: "/pages/about", method: "any", max_requests: 3i64, per: "minute" }).await?;
    create!(RateLimit { path: "/search", method: "post", max_requests: 1i64, per: "minute" }).await?;

    // The address's own limit, not the wider one.
    for _ in 0..3 {
        app.get("/pages/about").await.assert_ok();
    }
    app.get("/pages/about").await.assert_status(429);
    // The wider one for the rest.
    app.get("/pages/team").await.assert_ok();
    app.get("/pages/team").await.assert_status(429);
    // A limit on sending leaves reading alone.
    for _ in 0..3 {
        app.get("/search").await.assert_header_missing("retry-after");
    }

    Ok(())
}

#[laravel::test]
async fn rate_limits_4_rules_are_checked_when_saved(app: Application) -> laravel::Result<()> {
    let staff = manager().await?;
    let add = |body: serde_json::Value| app.post("/admin/rate-limits").acting_as(&staff).json(body);

    add(rule("contact", "any", 5, "minute")).await.assert_invalid(&["path"]);
    add(rule("/admin/*", "any", 5, "minute")).await.assert_invalid(&["path"]);
    add(rule("/build/*", "any", 5, "minute")).await.assert_invalid(&["path"]);
    add(rule("/contact", "put", 5, "minute")).await.assert_invalid(&["method"]);
    add(rule("/contact", "any", 0, "minute")).await.assert_invalid(&["max_requests"]);
    add(rule("/contact", "any", 5, "week")).await.assert_invalid(&["per"]);

    add(rule("/blog*", "any", 100, "minute")).await.assert_redirect();
    assert_eq!(RateLimit::on_site().first().await?.unwrap().path, "/blog/*");
    add(rule("/blog/", "any", 100, "minute")).await.assert_redirect();
    add(rule("/blog", "any", 50, "hour")).await.assert_invalid(&["path"]);
    add(rule("/blog", "post", 5, "minute")).await.assert_redirect();

    Ok(())
}

#[laravel::test]
async fn rate_limits_5_a_whole_site_limit_passes_the_admin_and_page_files_by(app: Application) -> laravel::Result<()> {
    let staff = manager().await?;
    create!(RateLimit { path: "/*", method: "any", max_requests: 1i64, per: "minute" }).await?;

    app.get("/").await.assert_ok();
    app.get("/").await.assert_status(429);
    for _ in 0..3 {
        app.get("/admin/rate-limits").acting_as(&staff).await.assert_ok();
        app.get("/up").await.assert_header_missing("retry-after");
        app.get("/build/missing.js").await.assert_header_missing("retry-after");
    }

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test]
async fn rate_limits_6_changes_apply_at_once(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    let staff = manager().await?;
    app.post("/admin/rate-limits")
        .acting_as(&staff)
        .json(rule("/pages/about", "any", 1, "minute"))
        .await
        .assert_redirect();
    app.get("/pages/about").await.assert_ok();
    app.get("/pages/about").await.assert_status(429);

    let saved = RateLimit::on_site().first().await?.unwrap();
    app.put(format!("/admin/rate-limits/{}", saved.id))
        .acting_as(&staff)
        .json(rule("/pages/about", "any", 5, "minute"))
        .await
        .assert_redirect();
    assert_eq!(RateLimit::on_site().first().await?.unwrap().max_requests, 5);
    app.get("/pages/about").await.assert_ok();

    app.delete(format!("/admin/rate-limits/{}", saved.id))
        .acting_as(&staff)
        .await
        .assert_redirect();
    for _ in 0..6 {
        app.get("/pages/about").await.assert_ok();
    }
    app.assert_database_has("audit_logs", json!({ "event": "rate_limit.updated" })).await;
    app.assert_database_has("audit_logs", json!({ "event": "rate_limit.deleted" })).await;

    Ok(())
}

#[laravel::test(app = rate_limits_off)]
async fn rate_limits_7_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    create!(RateLimit { path: "/*", method: "any", max_requests: 1i64, per: "minute" }).await?;

    app.get("/").await.assert_ok();
    app.get("/").await.assert_ok();
    app.get("/admin/rate-limits").await.assert_not_found();

    Ok(())
}

fn rate_limits_off() -> Application {
    with_module("rate_limits", false).create()
}