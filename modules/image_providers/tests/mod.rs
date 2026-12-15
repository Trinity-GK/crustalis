//! Image services: every size of a media-library image is the service's URL, built on the server,
//! with the editor's crop and focal point, and the service's origin in the content security policy.

use cms_module_media::models::Media;
#[cfg(module = "pages")]
use cms_module_pages::models::Page;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

async fn photo(directory: &str) -> laravel::Result<Media> {
    create!(Media {
        disk: "public",
        directory: directory,
        original_name: "photo.jpg",
        mime: "image/jpeg",
        size: 1000_i64,
        width: 1000,
        height: 500,
    })
    .await
}

#[cfg(module = "pages")]
/// A page showing a 3200×1600 banner from the library.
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

async fn framed(media: &mut Media) -> laravel::Result<()> {
    update!(media {
        focal_x: Some(30.0),
        focal_y: Some(70.0),
        crop_x: Some(10.0),
        crop_y: Some(20.0),
        crop_width: Some(50.0),
        crop_height: Some(60.0),
    })
    .await
}

fn with(provider: &str, settings: &[(&str, &str)]) -> Application {
    let mut envs = vec![
        // The CSP is sent outside debug mode.
        ("APP_DEBUG", "false"),
        ("IMAGE_FORMATS", "avif,webp"),
        ("IMAGE_PROVIDER", provider),
    ];
    envs.extend_from_slice(settings);
    app::testing::configure().with_envs(envs).create()
}

fn imgproxy() -> Application {
    with(
        "imgproxy",
        &[
            ("IMGPROXY_URL", "https://images.example.com/"),
            ("IMGPROXY_KEY", "736563726574"),
            ("IMGPROXY_SALT", "68656C6C6F"),
        ],
    )
}

fn cloudflare() -> Application {
    with("cloudflare", &[])
}

fn imgix() -> Application {
    with(
        "imgix",
        &[("IMGIX_URL", "https://example.imgix.net/"), ("IMGIX_TOKEN", "aaAAbbBB")],
    )
}

fn bunny() -> Application {
    with("bunny", &[("BUNNY_URL", "https://example.b-cdn.net")])
}

fn unsigned_imgproxy() -> Application {
    with("imgproxy", &[("IMGPROXY_URL", "https://images.example.com")])
}

fn unsigned_imgix() -> Application {
    with("imgix", &[("IMGIX_URL", "https://example.imgix.net")])
}

#[cfg(module = "pages")]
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

#[laravel::test(app = imgproxy)]
async fn image_4_imgproxy_urls_carry_the_crop_and_focus_point(_app: Application) -> laravel::Result<()> {
    let mut media = photo("01framed").await?;
    framed(&mut media).await?;

    let sources = media.sources(640).unwrap();
    // Pixels of the 1000×500 source; the focus is (30−10)/50 across and (70−20)/60 down the crop.
    assert!(
        sources
            .srcset
            .contains("/c:500:300:nowe:100:100/rs:fit:320:0/g:fp:0.4:0.833/"),
        "{}",
        sources.srcset
    );
    let webp = sources.webp.unwrap();
    assert!(webp.contains(".webp 320w"), "{webp}");

    Ok(())
}

#[cfg(module = "pages")]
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

#[laravel::test(app = cloudflare)]
async fn image_4_cloudflare_urls_trim_to_the_crop_with_gravity(_app: Application) -> laravel::Result<()> {
    let mut media = photo("01framed").await?;
    update!(media {
        focal_x: Some(25.0),
        focal_y: Some(75.0)
    })
    .await?;
    let sources = media.sources(640).unwrap();
    assert!(
        sources
            .srcset
            .contains("/cdn-cgi/image/width=320,fit=scale-down,gravity=0.25x0.75/storage/media/01framed/large.jpg")
    );
    assert!(
        sources
            .webp
            .unwrap()
            .contains("/cdn-cgi/image/width=640,fit=scale-down,format=webp,gravity=0.25x0.75/storage/media/01framed/large.jpg 640w")
    );

    framed(&mut media).await?;
    let srcset = media.sources(640).unwrap().srcset;
    assert!(
        srcset.contains("fit=scale-down,trim=100;400;100;100,gravity=0.4x0.833/"),
        "{srcset}"
    );

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test(app = imgix)]
async fn image_9_imgix_serves_signed_sizes_with_the_crop(app: Application) -> laravel::Result<()> {
    use md5::{Digest, Md5};

    banner().await?;
    let response = app.get("/pages/gallery").await;
    response.assert_header_contains("content-security-policy", "https://example.imgix.net");
    response.assert_inertia().satisfies("bodyHtml", |html: String| {
        let query = "?w=640&fit=max&fm=avif";
        let signature = hex::encode(Md5::digest(format!("aaAAbbBB/storage/media/01banner/large.jpg{query}")));
        html.contains(&format!(
            "https://example.imgix.net/storage/media/01banner/large.jpg{query}&s={signature} 640w"
        ))
    });

    let mut media = photo("01framed").await?;
    framed(&mut media).await?;
    let srcset = media.sources(640).unwrap().srcset;
    assert!(
        srcset.contains("https://example.imgix.net/storage/media/01framed/large.jpg?rect=100,100,500,300&w=320&fit=max&s="),
        "{srcset}"
    );

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test(app = bunny)]
async fn image_9_bunny_optimizer_crops_then_resizes(app: Application) -> laravel::Result<()> {
    banner().await?;
    let response = app.get("/pages/gallery").await;
    response.assert_header_contains("content-security-policy", "https://example.b-cdn.net");
    response.assert_inertia().satisfies("bodyHtml", |html: String| {
        html.contains("https://example.b-cdn.net/storage/media/01banner/large.jpg?width=640&format=webp 640w")
    });

    let mut media = photo("01framed").await?;
    framed(&mut media).await?;
    let srcset = media.sources(640).unwrap().srcset;
    assert!(
        srcset.contains("https://example.b-cdn.net/storage/media/01framed/large.jpg?crop=500,300,100,100&width=320 320w"),
        "{srcset}"
    );

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test(app = unsigned_imgproxy)]
async fn image_3_imgproxy_without_a_key_falls_back_to_local(app: Application) -> laravel::Result<()> {
    let media = banner().await?;

    app.get("/pages/gallery")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(&format!("/img/{}/w640.avif 640w", media.directory)) && !html.contains("images.example.com")
        });
    assert!(
        app::modules::checks(&laravel::config())
            .iter()
            .any(|check| check.module == "media" && check.message.contains("IMGPROXY_KEY"))
    );

    Ok(())
}

#[laravel::test(app = unsigned_imgix)]
async fn image_9_imgix_without_a_token_falls_back_to_local(_app: Application) -> laravel::Result<()> {
    let media = photo("01ix").await?;

    assert!(media.sources(640).unwrap().srcset.contains(&format!("/img/{}/w320.jpg", media.directory)));
    assert!(
        app::modules::checks(&laravel::config())
            .iter()
            .any(|check| check.module == "media" && check.message.contains("IMGIX_TOKEN"))
    );

    Ok(())
}