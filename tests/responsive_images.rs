use std::io::Cursor;

use app::models::{Media, Page};
use laravel::model::create;
use laravel::storage;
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

    let id = media.id;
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

async fn banner() -> laravel::Result<Media> {
    let media = create!(Media {
        disk: "public",
        directory: "01banner",
        original_name: "banner.jpg",
        mime: "image/jpeg",
        size: 1000_i64,
        width: 3200,
        height: 1600,
    })
    .await?;

    create!(Page::factory().published() {
        slug: "gallery",
        body: "![Banner](/storage/media/01banner/large.jpg)",
    })
    .await?;

    Ok(media)
}

fn imgproxy() -> Application {
    app::testing::configure()
        .with_envs([
            // The CSP is sent outside debug mode.
            ("APP_DEBUG", "false"),
            ("IMAGE_FORMATS", "avif,webp"),
            ("IMAGE_PROVIDER", "imgproxy"),
            ("IMGPROXY_URL", "https://images.example.com/"),
            ("IMGPROXY_KEY", "736563726574"),
            ("IMGPROXY_SALT", "68656C6C6F"),
        ])
        .create()
}

#[laravel::test(app = imgproxy)]
async fn image_3_imgproxy_serves_signed_sizes(app: Application) -> laravel::Result<()> {
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use hmac::{Hmac, KeyInit, Mac};

    banner().await?;
    let app_url = laravel::config().app.url.to_string().trim_end_matches('/').to_owned();

    let response = app.get("/pages/gallery").await;
    response.assert_header_contains("content-security-policy", "https://images.example.com");
    let mut html = String::new();
    response.assert_inertia().satisfies("bodyHtml", |body: String| {
        html = body;
        true
    });

    // Every size is an imgproxy URL whose signature covers the rest of the path.
    let urls: Vec<&str> = html
        .split("https://images.example.com/")
        .skip(1)
        .map(|rest| rest.split([' ', '"']).next().unwrap())
        .collect();
    assert_eq!(urls.len(), 18, "{html}");
    for url in &urls {
        let (signature, path) = url.split_once('/').unwrap();
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(b"secret").unwrap();
        mac.update(b"hello");
        mac.update(format!("/{path}").as_bytes());
        assert_eq!(signature, URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()), "{url}");
    }

    let source = |name: &str| URL_SAFE_NO_PAD.encode(format!("{app_url}/storage/media/01banner/{name}"));
    assert!(
        urls.iter()
            .any(|url| url.ends_with(&format!("/rs:fit:640:0/{}.avif", source("large.jpg"))))
    );
    assert!(
        urls.iter()
            .any(|url| url.ends_with(&format!("/rs:fit:1920:0/{}.jpg", source("original.jpg"))))
    );

    Ok(())
}

fn cloudflare() -> Application {
    app::testing::configure()
        .with_envs([("IMAGE_PROVIDER", "cloudflare"), ("IMAGE_FORMATS", "avif,webp")])
        .create()
}

#[laravel::test(app = cloudflare)]
async fn image_3_cloudflare_resizes_on_the_sites_own_zone(app: Application) -> laravel::Result<()> {
    banner().await?;

    app.get("/pages/gallery")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains("/cdn-cgi/image/width=640,fit=scale-down,format=avif/storage/media/01banner/large.jpg 640w")
                && html.contains("/cdn-cgi/image/width=1920,fit=scale-down/storage/media/01banner/original.jpg 1920w")
                && !html.contains("/img/")
        });

    Ok(())
}

fn unsigned_imgproxy() -> Application {
    app::testing::configure()
        .with_envs([
            ("IMAGE_PROVIDER", "imgproxy"),
            ("IMGPROXY_URL", "https://images.example.com"),
            ("IMAGE_FORMATS", "avif,webp"),
        ])
        .create()
}

#[laravel::test(app = unsigned_imgproxy)]
async fn image_3_imgproxy_without_a_key_falls_back_to_local(app: Application) -> laravel::Result<()> {
    let media = banner().await?;

    app.get("/pages/gallery")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(&format!("/img/{}/w640.avif 640w", media.id)) && !html.contains("images.example.com")
        });
    assert!(
        app::support::deployment_checks::warnings(&laravel::config())
            .iter()
            .any(|warning| warning.contains("IMGPROXY_KEY"))
    );

    Ok(())
}
