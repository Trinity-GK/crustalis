
use cms_module_media::models::Media;
use cms_module_pages::models::Page;
use laravel::model::create;
use laravel::testing::prelude::*;

/// AVIF and WebP both, so these tests cover the fuller `<picture>`; the default is WebP alone.
fn both() -> Application {
    app::testing::configure()
        .with_env("IMAGE_FORMATS", "avif,webp")
        .create()
}

#[laravel::test(app = both)]
async fn media_4_page_images_from_the_library_are_responsive(app: Application) -> laravel::Result<()> {
    let media = create!(Media {
        disk: "public",
        directory: "01demo",
        original_name: "banner.jpg",
        mime: "image/jpeg",
        size: 1000_i64,
        width: 3200,
        height: 1600,
    })
    .await?;

    create!(Page::factory().published() {
        slug: "gallery",
        body: "![Banner](/storage/media/01demo/thumb.jpg)\n\n![Elsewhere](https://example.com/cat.png)",
    })
    .await?;

    let id = media.directory.clone();
    let widths = [320, 640, 960, 1280, 1600, 1920];
    let srcset = |extension: &str| {
        widths
            .iter()
            .map(|width| format!("/img/{id}/w{width}.{extension} {width}w"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    app.get("/pages/gallery")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(&format!(
                r#"<picture><source type="image/avif" srcset="{}""#,
                srcset("avif")
            )) && html.contains(&format!(r#"<source type="image/webp" srcset="{}""#, srcset("webp")))
                && html.contains(r#"src="/storage/media/01demo/large.jpg""#)
                && html.contains(&format!(r#"srcset="{}""#, srcset("jpg")))
                && html.contains(r#"width="1600" height="800""#)
                && html.contains(r#"alt="Banner""#)
                && html.contains("</picture>")
                && html.contains(
                    r#"<img src="https://example.com/cat.png" alt="Elsewhere" loading="lazy" decoding="async">"#,
                )
        });

    Ok(())
}
