//! The seo module: the sitemap lists what visitors can open, robots.txt points at it, and live
//! pages describe themselves to search engines.

use app::models::User;
use cms_module_pages::models::{Page, PageTranslation};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

async fn sitemap(app: &Application) -> String {
    app.get("/sitemap.xml").await.assert_ok().text()
}

#[laravel::test]
async fn seo_module_1_the_sitemap_lists_only_live_pages(app: Application) -> laravel::Result<()> {
    let live = Page::factory().published().create().await?;
    let draft = Page::factory().create().await?;
    let trashed = Page::factory().published().trashed().create().await?;
    create!(Page::factory().published() { slug: "hidden", noindex: true }).await?;

    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/xml")
        .assert_see(&format!("/pages/{}", live.slug))
        .assert_dont_see(&format!("/pages/{}", draft.slug))
        .assert_dont_see(&format!("/pages/{}", trashed.slug))
        .assert_dont_see("/pages/hidden");

    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_see("Sitemap:")
        .assert_see("Disallow: /settings");

    Ok(())
}

#[laravel::test]
async fn seo_module_2_posts_nested_pages_and_translations_are_listed(app: Application) -> laravel::Result<()> {
    create!(Page::factory().post().published() { slug: "launch", title: "Launch day", body: "We launched." }).await?;
    create!(Page::factory().post() { slug: "secret", title: "Secret launch", body: "Not yet." }).await?;
    let about = create!(Page::factory().published() { slug: "about" }).await?;
    create!(Page::factory().published() { slug: "team", parent_id: Some(about.id) }).await?;
    let welcome = create!(Page::factory().published() { slug: "welcome", title: "Welcome" }).await?;
    create!(PageTranslation {
        page_id: welcome.id,
        locale: "ja",
        title: "ようこそ",
        slug: "youkoso",
        body: "…",
    })
    .await?;
    let draft = Page::factory().create().await?;
    create!(PageTranslation {
        page_id: draft.id,
        locale: "ja",
        title: "下書き",
        slug: "shitagaki",
        body: "…",
    })
    .await?;

    let xml = sitemap(&app).await;
    assert!(xml.contains("/blog/launch</loc>"));
    assert!(xml.contains("/blog</loc>"));
    assert!(!xml.contains("secret"));
    assert!(xml.contains("/pages/about/team</loc>"));
    assert!(xml.contains("/ja/pages/youkoso</loc>"));
    assert!(xml.contains(r#"hreflang="en" href=""#) && xml.contains(r#"/pages/welcome"/>"#));
    assert!(!xml.contains("shitagaki"));

    Ok(())
}

/// The sitemap is cached with the site's content, so edits, translations and unpublishing show in
/// it at once, and a scheduled page joins it when it goes live.
#[laravel::test]
async fn seo_module_3_the_sitemap_follows_edits_at_once(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = create!(Page::factory().published() { title: "First", slug: "news", body: "one" }).await?;
    sitemap(&app).await;

    app.put(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&editor)
        .form([("title", "ニュース"), ("slug", "nyusu"), ("body", "本文")])
        .await
        .assert_redirect();
    assert!(sitemap(&app).await.contains("/ja/pages/nyusu"));

    app.delete(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(!sitemap(&app).await.contains("/ja/pages/nyusu"));

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(json!({ "title": "First", "slug": "news", "body": "one", "status": "draft" }))
        .await
        .assert_redirect();
    assert!(!sitemap(&app).await.contains("/pages/news"));

    let at = laravel::now().plus(2.hours()).timestamp();
    app.post("/admin/pages")
        .acting_as(&editor)
        .json(json!({ "title": "Launch", "slug": "launch", "body": "soon", "status": "published", "published_at": at }))
        .await
        .assert_redirect_contains("/admin/pages/");
    assert!(!sitemap(&app).await.contains("launch"));
    app.travel(3.hours());
    app.command("pages:publish-scheduled").await.assert_successful();
    assert!(sitemap(&app).await.contains("launch"));

    Ok(())
}

#[laravel::test]
async fn seo_module_4_search_engines_get_structured_data(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    create!(Page::factory().published() { slug: "about", title: "About us", excerpt: "Who we are." }).await?;
    let draft = create!(Page::factory() { slug: "plans" }).await?;

    app.get("/")
        .await
        .assert_head()
        .schema("WebSite")
        .schema("Organization");

    let response = app.get("/pages/about").await;
    response.assert_head().schema("Article").schema("BreadcrumbList");
    let html = response.text();
    assert!(html.contains(r#""headline":"About us""#), "{html}");
    assert!(html.contains(r#""description":"Who we are.""#));
    assert!(html.contains("/pages/about"));

    // Drafts previewed by staff describe nothing.
    let preview = app
        .get(format!("/pages/{}", draft.slug))
        .acting_as(&editor)
        .await
        .text();
    assert!(!preview.contains("application/ld+json"));

    Ok(())
}

fn switched_off() -> Application {
    app::testing::configure().with_env("SEO_ENABLED", "false").create()
}

#[laravel::test(app = switched_off)]
async fn seo_module_5_switched_off_there_is_no_sitemap_or_structured_data(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { slug: "about", title: "About us" }).await?;

    app.get("/sitemap.xml").await.assert_not_found();
    app.get("/robots.txt").await.assert_not_found();
    assert!(!app.get("/pages/about").await.assert_ok().text().contains("application/ld+json"));

    Ok(())
}
