use std::io::Cursor;

use cms_module_media::models::Media;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

/// AVIF and WebP both, so these tests cover the fuller `<picture>`; the default is WebP alone.
fn both() -> Application {
    app::testing::configure()
        .with_env("IMAGE_FORMATS", "avif,webp")
        .create()
}

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::DynamicImage::new_rgb8(width, height)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Jpeg)
        .unwrap();
    bytes
}

#[laravel::test(app = both)]
async fn image_2_sized_copies_are_made_on_demand_and_kept(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    disk.put("media/01photo/original.jpg", jpeg(1000, 500).as_slice())
        .await?;
    disk.put("media/01photo/large.jpg", jpeg(1000, 500).as_slice()).await?;

    let media = create!(Media {
        disk: "public",
        directory: "01photo",
        original_name: "photo.jpg",
        mime: "image/jpeg",
        size: 1000_i64,
        width: 1000,
        height: 500,
    })
    .await?;

    let response = app.get(format!("/img/{}/w640.avif", media.id)).await;
    response
        .assert_ok()
        .assert_header("content-type", "image/avif")
        .assert_header("cache-control", "public, max-age=31536000, immutable");
    disk.assert_exists("media/01photo/w640.avif").await;

    app.get(format!("/img/{}/w320.jpg", media.id))
        .await
        .assert_ok()
        .assert_header("content-type", "image/jpeg");
    let small = image::load_from_memory(&disk.get("media/01photo/w320.jpg").await?).unwrap();
    assert_eq!((small.width(), small.height()), (320, 160));

    // Only listed widths, and only the offered formats or the image's own.
    for variant in ["w500.jpg", "w640.png", "w640.bmp", "640.jpg", "w640", "w99999.avif"] {
        app.get(format!("/img/{}/{variant}", media.id)).await.assert_not_found();
    }

    Ok(())
}
