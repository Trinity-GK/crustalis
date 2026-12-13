//! Link-preview images: a card per live page and one for the site.

use cms_module_pages::models::Page;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn og_2_live_pages_and_the_site_have_preview_cards(app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory().published() { title: "About us", slug: "about" }).await?;
    let draft = create!(Page::factory() { title: "Secret plans", slug: "secret" }).await?;

    // The card itself (size, text, escaping) is tested in modules/og_images/src/cards.rs.
    app.get(format!("/og/pages/{}/card.png", page.id))
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");

    app.get(format!("/og/pages/{}/card.png", draft.id))
        .await
        .assert_not_found();
    app.get("/og/site.png")
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");

    app.get("/pages/about")
        .await
        .assert_inertia()
        .satisfies("seo.image", |url: String| {
            url.starts_with(&format!("/og/pages/{}/card.png?locale=en&v=", page.id))
        })
        .equals("site.shareImage", "/og/site.png");

    Ok(())
}
