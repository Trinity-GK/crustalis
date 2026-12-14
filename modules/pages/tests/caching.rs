//! The public site caches what it builds from page content, and every content change refreshes it.

// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

use app::models::User;
use cms_module_pages::models::{Page, PageTranslation};
use laravel::db::{self, col};
use laravel::model::create;
use laravel::testing::prelude::*;

/// Changes a title behind the app's back (no model events), so only the cache can explain an
/// old title still showing.
async fn sneak_title(page: &Page, title: &str) -> laravel::Result<()> {
    db::table("pages")
        .filter(col("id").eq(page.id))
        .update(db::values! { title: title })
        .await?;

    Ok(())
}

#[laravel::test]
async fn page_14_live_pages_are_served_from_the_cache(app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory().published() { title: "Cached", slug: "cached", body: "**old**" }).await?;

    app.get("/pages/cached").await.assert_ok();
    app.get("/").await.assert_inertia().equals("pages.0.title", "Cached");

    db::table("pages")
        .filter(col("id").eq(page.id))
        .update(db::values! { body: "**new**" })
        .await?;
    sneak_title(&page, "Sneaked").await?;

    app.get("/pages/cached")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| html.contains("old"));
    app.get("/").await.assert_inertia().equals("pages.0.title", "Cached");

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_14_edits_publishing_and_translations_show_at_once(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let page = create!(Page::factory().published() { title: "First", slug: "news", body: "one" }).await?;

    app.get("/pages/news").await.assert_ok();

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(json!({ "title": "Second", "slug": "news", "body": "two", "status": "published" }))
        .await
        .assert_redirect();

    app.get("/pages/news")
        .await
        .assert_inertia()
        .equals("page.title", "Second")
        .satisfies("bodyHtml", |html: String| html.contains("two"));
    app.get("/").await.assert_inertia().equals("pages.0.title", "Second");

    app.put(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&editor)
        .form([("title", "ニュース"), ("slug", "nyusu"), ("body", "本文")])
        .await
        .assert_redirect();

    app.get("/pages/news")
        .await
        .assert_inertia()
        .satisfies("alternates", |alternates: Vec<serde_json::Value>| alternates.len() == 2);

    app.delete(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(
        PageTranslation::first_where(PageTranslation::page_id.eq(page.id))
            .await?
            .is_none()
    );

    // Unpublishing takes it off the site straight away.
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(json!({ "title": "Second", "slug": "news", "body": "two", "status": "draft" }))
        .await
        .assert_redirect();
    app.get("/pages/news").await.assert_not_found();
    app.get("/").await.assert_inertia().has_count("pages", 0);

    Ok(())
}

#[laravel::test]
async fn page_14_staff_previews_of_drafts_are_never_cached(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let draft = create!(Page::factory() { title: "Draft", slug: "draft" }).await?;

    app.get("/pages/draft").acting_as(&editor).await.assert_ok();
    sneak_title(&draft, "Draft, edited").await?;

    app.get("/pages/draft")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("page.title", "Draft, edited");

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_16_scheduled_pages_go_live_at_their_time(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let at = laravel::now().plus(2.hours()).timestamp();

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(json!({ "title": "Launch", "slug": "launch", "body": "soon", "status": "published", "published_at": at }))
        .await
        .assert_redirect_contains("/admin/pages/");

    let page = Page::first_where(Page::slug.eq("launch")).await?.unwrap();
    assert!(page.is_scheduled());

    app.get("/pages/launch").await.assert_not_found();
    app.get("/pages/launch").acting_as(&editor).await.assert_ok();
    app.get("/").await.assert_inertia().equals("pages", json!([]));
    app.command("pages:publish-scheduled").await.assert_successful();

    app.travel(3.hours());

    app.get("/pages/launch").await.assert_ok();
    app.command("pages:publish-scheduled").await.assert_successful();
    app.get("/").await.assert_inertia().equals("pages.0.title", "Launch");

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_16_publishers_can_move_a_live_page_to_later(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let page = create!(Page::factory().published() { slug: "live" }).await?;
    let later = laravel::now().plus(1.days()).timestamp();

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(json!({ "title": "Live", "slug": "live", "body": "x", "status": "published", "published_at": later }))
        .await
        .assert_redirect();

    assert!(page.fresh().await?.unwrap().is_scheduled());
    app.get("/pages/live").await.assert_not_found();

    Ok(())
}
