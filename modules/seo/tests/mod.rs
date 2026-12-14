//! The seo module: robots.txt keeps crawlers off private addresses and points at the sitemap
//! module's sitemap, and live pages describe themselves to search engines.

use app::models::User;
use cms_module_pages::models::Page;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

#[laravel::test]
async fn seo_module_1_robots_txt_keeps_crawlers_off_private_addresses(app: Application) {
    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/plain")
        .assert_see("Disallow: /settings")
        .assert_see("Disallow: /api")
        .assert_see(&format!("Sitemap: {}/sitemap.xml", app::support::seo::site_base()));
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
async fn seo_module_5_switched_off_there_is_no_robots_txt_or_structured_data(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { slug: "about", title: "About us" }).await?;

    app.get("/robots.txt").await.assert_not_found();
    // The sitemap is the sitemap module's.
    app.get("/sitemap.xml").await.assert_ok();
    assert!(!app.get("/pages/about").await.assert_ok().text().contains("application/ld+json"));

    Ok(())
}
