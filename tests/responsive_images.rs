use app::models::{Media, Page};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn media_4_page_images_from_the_library_are_responsive(app: Application) -> laravel::Result<()> {
    create!(Media {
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

    app.get("/pages/gallery")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(r#"src="/storage/media/01demo/large.jpg""#)
                && html
                    .contains(r#"srcset="/storage/media/01demo/thumb.jpg 400w, /storage/media/01demo/large.jpg 1600w""#)
                && html.contains(r#"width="1600" height="800""#)
                && html.contains(r#"alt="Banner""#)
                && html.contains(
                    r#"<img src="https://example.com/cat.png" alt="Elsewhere" loading="lazy" decoding="async">"#,
                )
        });

    Ok(())
}
