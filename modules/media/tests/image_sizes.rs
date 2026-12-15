// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

use std::io::Cursor;

use app::models::User;
use cms_module_media::models::Media;
use cms_module_media::support::image_sizes::PrepareImageSizes;
use laravel::model::create;
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;

async fn image(directory: &str, width: i32) -> laravel::Result<Media> {
    create!(Media {
        disk: "public",
        directory: directory,
        original_name: "photo.jpg",
        mime: "image/jpeg",
        size: 1000_i64,
        width: width,
        height: width / 2,
    })
    .await
}

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::DynamicImage::new_rgb8(width, height)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Jpeg)
        .unwrap();
    bytes
}

#[cfg(module = "admin")]
#[laravel::test]
async fn image_5_prepare_sizes_queues_every_image(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let editor = User::factory().editor().with_two_factor().create().await?;
    image("01one", 800).await?;
    image("01two", 2000).await?;
    create!(Media {
        disk: "public",
        directory: "01doc",
        original_name: "price-list.pdf",
        mime: "application/pdf",
        size: 1000_i64,
        width: 0,
        height: 0,
    })
    .await?;

    app.post("/admin/media/sizes")
        .acting_as(&editor)
        .await
        .assert_redirect();
    queue.assert_pushed_times::<PrepareImageSizes>(2);

    let reader = User::factory().create().await?;
    app.post("/admin/media/sizes")
        .acting_as(&reader)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn image_5_every_size_a_srcset_can_ask_for_is_made_ahead(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    disk.put("media/01wide/original.jpg", jpeg(1000, 500).as_slice())
        .await?;
    disk.put("media/01wide/large.jpg", jpeg(1000, 500).as_slice()).await?;
    let media = image("01wide", 1000).await?;

    app.job(PrepareImageSizes { media: media.clone() })
        .await
        .assert_succeeded();

    // 320, 640 and 960 are below its own 1,000 px, and 1,280 covers it; nothing wider is made.
    for width in [320, 640, 960, 1280] {
        for extension in ["jpg", "lossy.webp"] {
            assert!(disk.exists(&format!("media/01wide/w{width}.{extension}")).await?);
        }
        // Only the formats IMAGE_FORMATS offers: WebP by default.
        assert!(!disk.exists(&format!("media/01wide/w{width}.avif")).await?);
    }
    assert!(!disk.exists("media/01wide/w1600.jpg").await?);

    // `/img` then serves the stored copy.
    app.get(format!("/img/{}/w640.webp", media.directory))
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp");

    Ok(())
}
