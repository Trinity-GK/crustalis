//! The content calendar: scheduled and published items by day, rescheduled by dragging.

use app::models::{AuditLog, User};
use cms_module_pages::models::{Page, PageStatus};
use app::testing::staff_with;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

fn in_days(days: i64) -> Timestamp {
    laravel::now().timestamp().saturating_add((days * 24).hours()).unwrap()
}

async fn scheduled(slug: &str, days: i64, content_type: &str) -> laravel::Result<Page> {
    create!(Page::factory() {
        slug,
        title: slug,
        content_type,
        status: PageStatus::Published,
        published_at: in_days(days),
    })
    .await
}

fn range() -> String {
    format!("/admin/calendar?from={}&to={}", in_days(-20), in_days(20))
}

#[laravel::test]
async fn calendar_1_shows_scheduled_and_published_items_by_type(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    scheduled("next-week", 7, "page").await?;
    scheduled("last-week", -7, "post").await?;
    scheduled("next-year", 300, "page").await?;
    create!(Page::factory() { slug: "draft" }).await?;

    let response = app.get(range()).acting_as(&editor).await;
    let inertia = response.assert_ok().assert_inertia();
    inertia.has_count("items", 2);
    inertia
        .equals("items.0.title", "last-week")
        .equals("items.0.scheduled", false);
    inertia
        .equals("items.1.title", "next-week")
        .equals("items.1.scheduled", true)
        .equals("items.1.canReschedule", true);
    inertia.equals("recent.0.title", "last-week").equals(
        "recent.0.editUrl",
        format!(
            "/admin/content/post/{}/edit",
            Page::first_where(Page::slug.eq("last-week")).await?.unwrap().id
        ),
    );

    let response = app.get(format!("{}&type=post", range())).acting_as(&editor).await;
    response
        .assert_inertia()
        .has_count("items", 1)
        .equals("items.0.title", "last-week");

    Ok(())
}

#[laravel::test]
async fn calendar_2_only_types_the_user_may_see(app: Application) -> laravel::Result<()> {
    let posts_only = staff_with(&["admin.access", "posts.view", "posts.edit"]).await?;
    scheduled("a-page", 3, "page").await?;
    scheduled("a-post", 3, "post").await?;

    let response = app.get(range()).acting_as(&posts_only).await;
    let inertia = response.assert_ok().assert_inertia();
    inertia
        .has_count("items", 1)
        .equals("items.0.title", "a-post")
        .equals("items.0.canReschedule", false);
    inertia.has_count("types", 1);

    let nobody = staff_with(&["admin.access"]).await?;
    app.get("/admin/calendar").acting_as(&nobody).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn calendar_3_publishers_reschedule_by_dragging(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let page = scheduled("launch", 5, "page").await?;
    let live = scheduled("live", -1, "page").await?;
    let target = in_days(9);

    app.put(format!("/admin/calendar/{}", page.id))
        .acting_as(&editor)
        .json(json!({ "published_at": target }))
        .await
        .assert_redirect();
    let moved = Page::find(page.id).await?.unwrap();
    assert_eq!(moved.published_at.map(|at| at.as_second()), Some(target.as_second()));
    assert!(
        AuditLog::query()
            .filter(AuditLog::event.eq("page.rescheduled"))
            .exists()
            .await?
    );

    // Not into the past, and not items that are already live.
    app.put(format!("/admin/calendar/{}", page.id))
        .acting_as(&editor)
        .json(json!({ "published_at": in_days(-2) }))
        .await
        .assert_invalid(&["published_at"]);
    app.put(format!("/admin/calendar/{}", live.id))
        .acting_as(&editor)
        .json(json!({ "published_at": target }))
        .await
        .assert_invalid(&["published_at"]);

    // Without publishing rights, nothing moves.
    let writer = staff_with(&["admin.access", "pages.view", "pages.edit"]).await?;
    app.put(format!("/admin/calendar/{}", page.id))
        .acting_as(&writer)
        .json(json!({ "published_at": in_days(12) }))
        .await
        .assert_forbidden();
    assert_eq!(
        Page::find(page.id)
            .await?
            .unwrap()
            .published_at
            .map(|at| at.as_second()),
        Some(target.as_second())
    );

    Ok(())
}

fn switched_off() -> Application {
    app::testing::with_module("calendar", false).create()
}

#[laravel::test(app = switched_off)]
async fn calendar_switched_off_serves_nothing(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/admin/calendar").acting_as(&admin).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn calendar_tools_show_what_is_coming_up(_app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    scheduled("a-page", 3, "page").await?;
    scheduled("a-post", 3, "post").await?;

    let nobody = staff_with(&["admin.access"]).await?;
    let refused = app::tools::call(&nobody, &config, false, "calendar_upcoming", json!({}))
        .await
        .unwrap_err();
    assert!(refused.contains("allowed"), "{refused}");

    let posts_only = staff_with(&["admin.access", "posts.view"]).await?;
    let upcoming = app::tools::call(
        &posts_only,
        &config,
        false,
        "calendar_upcoming",
        json!({ "from": in_days(-20), "to": in_days(20) }),
    )
    .await
    .unwrap();
    assert_eq!(upcoming["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(upcoming["items"][0]["title"], "a-post");
    assert_eq!(upcoming["items"][0]["scheduled"], true);

    Ok(())
}
