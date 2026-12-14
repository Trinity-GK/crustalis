//! The media library's "Used in" and unused filter for what pages use (`media_uses`): bodies,
//! translations and share images.

use app::models::User;
use cms_module_media::models::Media;
use cms_module_pages::models::{Page, PageTranslation};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

async fn file(name: &str) -> laravel::Result<Media> {
    create!(Media {
        disk: "public",
        directory: format!("01{}", name.replace(['.', ' '], "")),
        original_name: name,
        mime: "image/jpeg",
        size: 100,
        width: 10,
        height: 10,
    })
    .await
}

#[laravel::test]
async fn media_usage_1_pages_translations_and_share_images_use_files(
    app: Application,
) -> laravel::Result<()> {
    let editor = editor().await?;
    let in_body = file("in body.jpg").await?;
    let shared = file("shared.jpg").await?;
    let translated = file("translated.jpg").await?;
    let in_setting = file("setting.jpg").await?;
    let unused = file("unused.jpg").await?;

    let page = create!(Page::factory().published() {
        title: "About",
        slug: "about",
        body: format!("![Team](/storage/media/{}/large.jpg)", in_body.directory),
        seo_image_id: Some(shared.id),
    })
    .await?;
    create!(PageTranslation {
        page_id: page.id,
        locale: "ja",
        title: "概要",
        slug: "gaiyo",
        body: format!("<img src=\"/img/{}/w640.avif\">", translated.id),
    })
    .await?;
    db::table("settings")
        .insert(values! { key: "footer_text", value: format!("/storage/media/{}/thumb.jpg", in_setting.directory) })
        .await?;

    app.get("/admin/media?unused=true")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("media.data", 1)
        .equals("media.data.0.id", unused.id)
        .has_count("media.data.0.usages", 0);

    app.get("/admin/media?search=in%20body")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("media.data.0.usages.0.label", "About")
        .equals("media.data.0.usages.0.url", format!("/admin/pages/{}/edit", page.id));
    app.get("/admin/media?search=shared")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("media.data.0.usages.0.label", "About (share image)");
    app.get("/admin/media?search=translated")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("media.data.0.usages.0.label", "概要 (ja)");
    app.get("/admin/media?search=setting")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("media.data.0.usages.0.label", "Setting: footer_text");

    Ok(())
}
