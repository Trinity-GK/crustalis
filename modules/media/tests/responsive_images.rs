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

    let response = app.get(format!("/img/{}/w640.avif", media.directory)).await;
    response
        .assert_ok()
        .assert_header("content-type", "image/avif")
        .assert_header("cache-control", "public, max-age=31536000, immutable");
    disk.assert_exists("media/01photo/w640.avif").await;

    app.get(format!("/img/{}/w320.jpg", media.directory))
        .await
        .assert_ok()
        .assert_header("content-type", "image/jpeg");
    let small = image::load_from_memory(&disk.get("media/01photo/w320.jpg").await?).unwrap();
    assert_eq!((small.width(), small.height()), (320, 160));

    // Only listed widths, and only the offered formats or the image's own.
    for variant in ["w500.jpg", "w640.png", "w640.bmp", "640.jpg", "w640", "w99999.avif"] {
        app.get(format!("/img/{}/{variant}", media.directory)).await.assert_not_found();
    }

    Ok(())
}

/// IMAGE-7: an image's sizes are at its upload's own unguessable name, so nobody can walk the ids
/// to images nobody has published, such as a member's pictures waiting for review. Images from
/// before 2.3.2 still answer on their old numbered addresses, which saved pages and sent emails use.
#[laravel::test(app = both)]
async fn image_7_sizes_are_found_by_name_not_by_number(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    for directory in ["01fresh", "01older"] {
        disk.put(&format!("media/{directory}/original.jpg"), jpeg(800, 400).as_slice())
            .await?;
        disk.put(&format!("media/{directory}/large.jpg"), jpeg(800, 400).as_slice())
            .await?;
    }
    let fresh = create!(Media {
        disk: "public",
        directory: "01fresh",
        original_name: "fresh.jpg",
        mime: "image/jpeg",
        size: 1000_i64,
        width: 800,
        height: 400,
    })
    .await?;
    let older = create!(Media {
        disk: "public",
        directory: "01older",
        original_name: "older.jpg",
        mime: "image/jpeg",
        size: 1000_i64,
        width: 800,
        height: 400,
    })
    .await?;
    laravel::db::table("media")
        .filter(laravel::db::col("id").eq(older.id))
        .update(laravel::db::values! { numbered_address: true })
        .await?;

    app.get(format!("/img/{}/w320.jpg", fresh.directory)).await.assert_ok();
    app.get(format!("/img/{}/w320.jpg", fresh.id)).await.assert_not_found();
    app.get(format!("/img/{}/w320.jpg", older.id)).await.assert_ok();
    app.get("/img/01nobody/w320.jpg").await.assert_not_found();

    Ok(())
}
