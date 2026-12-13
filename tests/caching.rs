//! The public site caches what it builds from page content, and every content change refreshes it.

use app::models::{Page, PageTranslation, User};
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

#[laravel::test]
async fn page_14_edits_publishing_and_translations_show_at_once(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let page = create!(Page::factory().published() { title: "First", slug: "news", body: "one" }).await?;

    app.get("/pages/news").await.assert_ok();
    app.get("/sitemap.xml").await.assert_ok();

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
    assert!(app.get("/sitemap.xml").await.text().contains("/ja/pages/nyusu"));

    app.delete(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(
        PageTranslation::first_where(PageTranslation::page_id.eq(page.id))
            .await?
            .is_none()
    );
    assert!(!app.get("/sitemap.xml").await.text().contains("/ja/pages/nyusu"));

    // Unpublishing takes it off the site straight away.
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(json!({ "title": "Second", "slug": "news", "body": "two", "status": "draft" }))
        .await
        .assert_redirect();
    app.get("/pages/news").await.assert_not_found();
    app.get("/").await.assert_inertia().has_count("pages", 0);
    assert!(!app.get("/sitemap.xml").await.text().contains("/pages/news"));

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
    app.get("/sitemap.xml").await.assert_ok().assert_dont_see("launch");
    app.command("pages:publish-scheduled").await.assert_successful();

    app.travel(3.hours());

    app.get("/pages/launch").await.assert_ok();
    app.command("pages:publish-scheduled").await.assert_successful();
    app.get("/").await.assert_inertia().equals("pages.0.title", "Launch");
    app.get("/sitemap.xml").await.assert_ok().assert_see("launch");

    Ok(())
}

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
