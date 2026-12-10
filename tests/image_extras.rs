use std::io::Cursor;

use app::models::{Media, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::DynamicImage::new_rgb8(width, height)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Jpeg)
        .unwrap();
    bytes
}

async fn photo(directory: &str, mime: &str) -> laravel::Result<Media> {
    create!(Media {
        disk: "public",
        directory: directory,
        original_name: "photo.jpg",
        mime: mime,
        size: 1000_i64,
        width: 1000,
        height: 500,
    })
    .await
}

#[laravel::test]
async fn image_5_img_serves_webp_except_for_gifs(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    disk.put("media/01webp/large.jpg", jpeg(1000, 500).as_slice()).await?;
    let media = photo("01webp", "image/jpeg").await?;

    app.get(format!("/img/{}/w640.webp", media.id))
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp");
    let copy = disk.get("media/01webp/w640.lossy.webp").await?;
    assert!(!copy.windows(4).any(|chunk| chunk == b"VP8L"), "lossy, not lossless");
    let copy = image::load_from_memory(&copy).unwrap();
    assert_eq!((copy.width(), copy.height()), (640, 320));

    let sources = media.sources(640).unwrap();
    assert!(
        sources
            .webp
            .as_deref()
            .unwrap()
            .contains(&format!("/img/{}/w640.webp 640w", media.id))
    );

    // WebP alone by default: no AVIF to make or decode.
    assert!(sources.avif.is_none());
    app.get(format!("/img/{}/w640.avif", media.id)).await.assert_not_found();

    let gif = photo("01gif", "image/gif").await?;
    assert!(gif.sources(640).unwrap().webp.is_none());
    app.get(format!("/img/{}/w640.webp", gif.id)).await.assert_not_found();
    app.get(format!("/img/{}/w640.avif", gif.id)).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn image_5_uploads_store_a_placeholder_and_old_media_is_backfilled(app: Application) -> laravel::Result<()> {
    // Every size is made by PrepareImageSizes, tested on its own in tests/image_sizes.rs.
    let _queue = queue::fake();
    storage::fake("public")?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/media")
        .acting_as(&editor)
        .attach("file", Attachment::fake_image("photo.png", 800, 400))
        .await
        .assert_redirect();
    let uploaded = Media::first_where(Media::original_name.eq("photo.png")).await?.unwrap();
    let placeholder = uploaded.placeholder.clone().unwrap();
    assert!(placeholder.starts_with("data:image/jpeg;base64,"));
    assert_eq!(uploaded.sources(640).unwrap().placeholder, Some(placeholder));

    // An image from before placeholders, one whose file is gone, and a document.
    let disk = storage::disk("public")?;
    disk.put("media/01old/thumb.jpg", jpeg(400, 200).as_slice()).await?;
    let old = photo("01old", "image/jpeg").await?;
    let missing = photo("01gone", "image/jpeg").await?;
    let document = photo("01doc", "application/pdf").await?;

    app.command("media:placeholders").await.assert_successful();

    assert!(
        old.fresh()
            .await?
            .unwrap()
            .placeholder
            .is_some_and(|data| data.starts_with("data:image/jpeg"))
    );
    assert!(missing.fresh().await?.unwrap().placeholder.is_none());
    assert!(document.fresh().await?.unwrap().placeholder.is_none());

    Ok(())
}

#[laravel::test]
async fn image_6_presets_size_the_srcset(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let media = create!(Media {
        disk: "public",
        directory: "01wide",
        original_name: "wide.jpg",
        mime: "image/jpeg",
        size: 1000_i64,
        width: 4000,
        height: 2000,
    })
    .await?;

    let widest = |srcset: &str| {
        srcset
            .rsplit(", ")
            .next()
            .unwrap()
            .split(' ')
            .nth(1)
            .unwrap()
            .to_owned()
    };
    assert_eq!(widest(&media.preset_sources("thumbnail").unwrap().srcset), "640w");
    assert_eq!(widest(&media.preset_sources("hero").unwrap().srcset), "2560w");
    assert!(media.preset_sources("billboard").is_none());

    // The media screen's cards use the thumbnail preset.
    app.get("/admin/media")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies("media.data.0.sources.srcset", |srcset: String| {
            widest(&srcset) == "640w"
        });

    Ok(())
}

fn avif_only() -> Application {
    app::testing::configure().with_env("IMAGE_FORMATS", "avif").create()
}

#[laravel::test(app = avif_only)]
async fn image_8_image_formats_picks_what_is_offered(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    disk.put("media/01avif/large.jpg", jpeg(1000, 500).as_slice()).await?;
    let media = photo("01avif", "image/jpeg").await?;

    let sources = media.sources(640).unwrap();
    assert!(sources.webp.is_none());
    assert!(
        sources
            .avif
            .unwrap()
            .contains(&format!("/img/{}/w640.avif 640w", media.id))
    );
    app.get(format!("/img/{}/w640.webp", media.id)).await.assert_not_found();
    app.get(format!("/img/{}/w640.avif", media.id))
        .await
        .assert_ok()
        .assert_header("content-type", "image/avif");

    Ok(())
}

fn cloudflare() -> Application {
    app::testing::configure()
        .with_env("IMAGE_PROVIDER", "cloudflare")
        .create()
}

#[laravel::test(app = cloudflare)]
async fn image_5_cloudflare_offers_webp(_app: Application) -> laravel::Result<()> {
    let media = photo("01cf", "image/jpeg").await?;
    assert!(
        media
            .sources(640)
            .unwrap()
            .webp
            .unwrap()
            .contains("/cdn-cgi/image/width=640,fit=scale-down,format=webp/storage/media/01cf/large.jpg 640w")
    );

    Ok(())
}

fn imgproxy() -> Application {
    app::testing::configure()
        .with_envs([
            ("IMAGE_PROVIDER", "imgproxy"),
            ("IMGPROXY_URL", "https://images.example.com/"),
            ("IMGPROXY_KEY", "736563726574"),
            ("IMGPROXY_SALT", "68656C6C6F"),
        ])
        .create()
}

#[laravel::test(app = imgproxy)]
async fn image_5_imgproxy_offers_webp(_app: Application) -> laravel::Result<()> {
    let media = photo("01ip", "image/jpeg").await?;
    let webp = media.sources(640).unwrap().webp.unwrap();
    assert!(webp.contains("/rs:fit:640:0/") && webp.contains(".webp 640w"), "{webp}");

    Ok(())
}
