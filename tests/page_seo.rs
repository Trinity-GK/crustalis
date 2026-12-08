//! Per-page search and sharing settings: a search title, meta description, share image and
//! "hide from search engines", each falling back when left empty.

use app::models::{Media, Page, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

fn site_name() -> String {
    laravel::config().app.name.clone()
}

async fn media(mime: &str) -> laravel::Result<Media> {
    create!(Media {
        disk: "public",
        directory: "01shareimg",
        original_name: "photo.jpg",
        mime,
        size: 1000_i64,
        width: 1200,
        height: 630,
    })
    .await
}

fn page_input(extra: serde_json::Value) -> serde_json::Value {
    let mut input = json!({
        "title": "About us",
        "slug": "about",
        "excerpt": "Who we are.",
        "body": "Hello.",
        "status": "published",
    });
    input
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    input
}

#[laravel::test]
async fn seo_4_empty_settings_fall_back_to_title_excerpt_and_card(app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory().published() {
        slug: "about",
        title: "About us",
        excerpt: "Who we are.",
    })
    .await?;

    app.get("/pages/about")
        .await
        .assert_head()
        .title(&format!("About us · {}", site_name()))
        .meta("description", "Who we are.")
        .missing("robots");

    let response = app.get("/pages/about").await;
    let inertia = response.assert_inertia();
    let image = inertia
        .prop("seo.image")
        .and_then(|image| image.as_str())
        .unwrap_or_default();
    assert!(image.starts_with(&format!("/og/pages/{}/card.png", page.id)));

    Ok(())
}

#[laravel::test]
async fn seo_4_set_values_replace_the_fallbacks(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let image = media("image/jpeg").await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(page_input(json!({
            "seo_title": "About the team",
            "seo_description": "The people behind the site.",
            "seo_image_id": image.id,
        })))
        .await
        .assert_redirect();

    app.get("/pages/about")
        .await
        .assert_head()
        .title(&format!("About the team · {}", site_name()))
        .meta("description", "The people behind the site.");

    app.get("/pages/about")
        .await
        .assert_inertia()
        .equals("seo.image", image.urls().large)
        .equals("seo.title", "About the team");

    Ok(())
}

#[laravel::test]
async fn seo_5_hidden_pages_get_noindex_and_leave_the_sitemap(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(page_input(json!({ "noindex": true })))
        .await
        .assert_redirect();
    create!(Page::factory().published() { slug: "listed" }).await?;

    // Visitors can still open it; search engines are asked not to index it.
    app.get("/pages/about").await.assert_ok().assert_head().has("robots");
    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_see("/pages/listed")
        .assert_dont_see("/pages/about");

    Ok(())
}

#[laravel::test]
async fn seo_6_settings_are_validated(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let document = media("application/pdf").await?;

    for (field, value) in [
        ("seo_title", json!("x".repeat(121))),
        ("seo_description", json!("x".repeat(301))),
        ("seo_image_id", json!(document.id)),
        ("seo_image_id", json!(999_999)),
    ] {
        app.post("/admin/pages")
            .acting_as(&editor)
            .json(page_input(json!({ field: value })))
            .await
            .assert_invalid(&[field]);
    }

    // Posts take the same settings.
    app.post("/admin/content/post")
        .acting_as(&editor)
        .json(page_input(json!({ "slug": "news", "seo_image_id": document.id })))
        .await
        .assert_invalid(&["seo_image_id"]);

    assert!(Page::first_where(Page::slug.eq("about")).await?.is_none());

    Ok(())
}
