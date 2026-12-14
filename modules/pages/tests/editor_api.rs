//! JSON endpoints behind the page editor: live Markdown preview and the image picker.

use app::models::User;
use cms_module_media::models::Media;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn image(name: &str, alt: &str) -> laravel::Result<Media> {
    create!(Media {
        disk: "public",
        directory: name.replace('.', ""),
        original_name: name,
        mime: "image/png",
        size: 10_i64,
        width: 800,
        height: 400,
        alt: alt.to_owned(),
    })
    .await
}

#[laravel::test]
async fn page_15_the_preview_renders_like_the_public_site(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    image("banner.png", "Banner").await?;

    app.post("/admin/markdown-previews")
        .acting_as(&editor)
        .json(json!({ "body": "**Bold** <script>alert(1)</script>\n\n![Banner](/storage/media/bannerpng/large.png)" }))
        .await
        .assert_ok()
        .assert_json_path_where("html", |html: String| {
            html.contains("<strong>Bold</strong>") && !html.contains("<script") && html.contains("srcset=")
        });

    let customer = User::factory().create().await?;
    app.post("/admin/markdown-previews")
        .acting_as(&customer)
        .json(json!({ "body": "x" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn page_15_writers_can_pick_images_from_the_library(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    image("banner.png", "Spring banner").await?;
    image("logo.png", "Company logo").await?;

    app.get("/admin/media-library")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json_path_where("items", |items: Vec<serde_json::Value>| items.len() == 2);

    app.get("/admin/media-library?search=spring")
        .acting_as(&editor)
        .await
        .assert_json_path_where("items", |items: Vec<serde_json::Value>| {
            items.len() == 1 && items[0]["urls"]["large"] == "/storage/media/bannerpng/large.png"
        });

    let customer = User::factory().create().await?;
    app.get("/admin/media-library")
        .acting_as(&customer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_visual_editor_gets_a_form_for_every_block(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin/block-types")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json_path("0.kind", "hero")
        .assert_json_path("0.fields.0.key", "title")
        .assert_json_path("0.fields.4.input", "button")
        .assert_json_path("2.kind", "gallery")
        .assert_json_path("2.images", true)
        .assert_json_path_where("", |types: Vec<serde_json::Value>| {
            let offered = |kind: &str| {
                types
                    .iter()
                    .any(|block| block["kind"] == kind && block["fields"][0]["key"].is_string())
            };
            (!app::modules::is_installed("forms") || offered("form"))
                && (!app::modules::is_installed("newsletter") || offered("newsletter"))
        });

    let customer = User::factory().create().await?;
    app.get("/admin/block-types")
        .acting_as(&customer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn page_20_the_editor_suggests_a_slug_for_each_title(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin/slug-suggestions?title=Caf%C3%A9%20%26%20Cr%C3%A8me%3A%20Our%20Story")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json_path("slug", "cafe-creme-our-story")
        .assert_json_path("fallback", false);

    // A title with nothing to make a slug from gets the type and random letters.
    let fallback = app
        .get("/admin/slug-suggestions?title=%E4%BC%9A%E7%A4%BE%E6%A6%82%E8%A6%81&content_type=post")
        .acting_as(&editor)
        .await;
    fallback.assert_json_path("fallback", true);
    let slug = fallback.json()["slug"].as_str().unwrap_or_default().to_owned();
    assert!(slug.starts_with("post-") && slug.len() == 13, "{slug}");

    app.get("/admin/slug-suggestions?title=About")
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();

    Ok(())
}
