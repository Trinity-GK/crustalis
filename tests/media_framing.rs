use std::io::Cursor;

use app::models::{Media, User};
use app::support::image_sizes::PrepareImageSizes;
use laravel::model::{create, update};
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;

async fn photo() -> laravel::Result<Media> {
    create!(Media {
        disk: "public",
        directory: "01framed",
        original_name: "photo.jpg",
        mime: "image/jpeg",
        size: 1000_i64,
        width: 1000,
        height: 500,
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

#[laravel::test]
async fn image_4_framing_is_clamped_and_validated(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let editor = User::factory().editor().with_two_factor().create().await?;
    let media = photo().await?;
    let url = format!("/admin/media/{}/framing", media.id);

    app.put(&url)
        .acting_as(&editor)
        .json(json!({
            "focal_x": 140.0, "focal_y": -5.0,
            "crop_x": -10.0, "crop_y": 20.0, "crop_width": 300.0, "crop_height": 50.0,
            "crop_aspect": "16:9",
        }))
        .await
        .assert_redirect();

    let saved = media.fresh().await?.unwrap();
    assert_eq!((saved.focal_x, saved.focal_y), (Some(100.0), Some(0.0)));
    assert_eq!(
        (saved.crop_x, saved.crop_y, saved.crop_width, saved.crop_height),
        (Some(0.0), Some(20.0), Some(100.0), Some(50.0))
    );
    assert_eq!(saved.crop_aspect.as_deref(), Some("16:9"));
    // The new framing's copies are made when a page first asks for them.
    queue.assert_not_pushed::<PrepareImageSizes>();

    // Half a crop, half a focal point and unknown ratios are refused.
    for body in [
        json!({ "crop_x": 10.0, "crop_y": 10.0 }),
        json!({ "focal_x": 10.0 }),
        json!({ "crop_x": 0, "crop_y": 0, "crop_width": 50, "crop_height": 50, "crop_aspect": "7:5" }),
    ] {
        app.put(&url).acting_as(&editor).json(body).await.assert_status(422);
    }

    // Clearing both brings the whole image back.
    app.put(&url).acting_as(&editor).json(json!({})).await.assert_redirect();
    let cleared = media.fresh().await?.unwrap();
    assert_eq!(
        (cleared.focal_x, cleared.crop_x, cleared.crop_aspect),
        (None, None, None)
    );

    let reader = User::factory().create().await?;
    app.put(&url)
        .acting_as(&reader)
        .json(json!({ "focal_x": 10.0, "focal_y": 10.0 }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn image_4_variants_honour_the_crop_and_change_with_it(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    disk.put("media/01framed/original.jpg", jpeg(1000, 500).as_slice())
        .await?;
    disk.put("media/01framed/large.jpg", jpeg(1000, 500).as_slice()).await?;
    let mut media = photo().await?;

    update!(media {
        crop_x: Some(25.0),
        crop_y: Some(0.0),
        crop_width: Some(50.0),
        crop_height: Some(100.0),
    })
    .await?;
    let key = media.framing_key().unwrap();
    let sources = media.sources(640).unwrap();
    assert_eq!((sources.width, sources.height), (500, 500));
    assert!(
        sources
            .srcset
            .contains(&format!("/img/{}/w320-{key}.jpg 320w", media.id))
    );

    app.get(format!("/img/{}/w320-{key}.jpg", media.id)).await.assert_ok();
    let cut = image::load_from_memory(&disk.get(&format!("media/01framed/w320-{key}.jpg")).await?).unwrap();
    assert_eq!((cut.width(), cut.height()), (320, 320));

    // The plain name and stale keys are refused, so no uncropped or outdated copy is served.
    app.get(format!("/img/{}/w320.jpg", media.id)).await.assert_not_found();
    update!(media {
        focal_x: Some(10.0),
        focal_y: Some(10.0)
    })
    .await?;
    let moved = media.framing_key().unwrap();
    assert_ne!(moved, key);
    app.get(format!("/img/{}/w320-{key}.jpg", media.id))
        .await
        .assert_not_found();
    app.get(format!("/img/{}/w320-{moved}.jpg", media.id)).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn image_4_the_focal_point_is_an_object_position_within_the_crop(_app: Application) -> laravel::Result<()> {
    let mut media = photo().await?;
    assert_eq!(media.object_position(), "50% 50%");
    assert!(media.framing_key().is_none());

    update!(media {
        focal_x: Some(30.0),
        focal_y: Some(70.0)
    })
    .await?;
    assert_eq!(media.sources(640).unwrap().position, "30% 70%");

    update!(media {
        crop_x: Some(20.0),
        crop_y: Some(50.0),
        crop_width: Some(40.0),
        crop_height: Some(50.0),
    })
    .await?;
    assert_eq!(media.object_position(), "25% 40%");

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
async fn image_4_imgproxy_urls_carry_the_crop_and_focus_point(_app: Application) -> laravel::Result<()> {
    let mut media = photo().await?;
    update!(media {
        focal_x: Some(30.0),
        focal_y: Some(70.0),
        crop_x: Some(10.0),
        crop_y: Some(20.0),
        crop_width: Some(50.0),
        crop_height: Some(60.0),
    })
    .await?;

    let srcset = media.sources(640).unwrap().srcset;
    // Pixels of the 1000×500 source; the focus is (30−10)/50 across and (70−20)/60 down the crop.
    assert!(
        srcset.contains("/c:500:300:nowe:100:100/rs:fit:320:0/g:fp:0.4:0.833/"),
        "{srcset}"
    );

    Ok(())
}

fn cloudflare() -> Application {
    app::testing::configure()
        .with_env("IMAGE_PROVIDER", "cloudflare")
        .create()
}

#[laravel::test(app = cloudflare)]
async fn image_4_cloudflare_urls_trim_to_the_crop_with_gravity(_app: Application) -> laravel::Result<()> {
    let mut media = photo().await?;
    update!(media {
        focal_x: Some(25.0),
        focal_y: Some(75.0)
    })
    .await?;
    assert!(
        media
            .sources(640)
            .unwrap()
            .srcset
            .contains("/cdn-cgi/image/width=320,fit=scale-down,gravity=0.25x0.75/storage/media/01framed/large.jpg")
    );

    update!(media {
        crop_x: Some(10.0),
        crop_y: Some(20.0),
        crop_width: Some(50.0),
        crop_height: Some(60.0),
    })
    .await?;
    let srcset = media.sources(640).unwrap().srcset;
    assert!(
        srcset.contains("fit=scale-down,trim=100;400;100;100,gravity=0.3x0.917/"),
        "{srcset}"
    );

    Ok(())
}
