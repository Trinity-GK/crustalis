//! The site installs as a web app and shows an offline page when the network is gone.

use laravel::testing::prelude::*;

fn production_mode() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

#[laravel::test]
async fn pwa_2_the_site_has_a_manifest_and_icons(app: Application) {
    let manifest = app
        .get("/manifest.webmanifest")
        .await
        .assert_ok()
        .assert_header("content-type", "application/manifest+json")
        .json();
    assert_eq!(manifest["start_url"], "/");
    assert_eq!(manifest["display"], "standalone");
    assert_eq!(manifest["icons"][1]["src"], "/icons/app-512.png");

    // The icon itself (size, format) is tested in src/support/og_images.rs.
    for icon in ["app-180.png", "app-192.png", "app-512.png"] {
        app.get(format!("/icons/{icon}"))
            .await
            .assert_ok()
            .assert_header("content-type", "image/png");
    }
    for icon in ["app-4096.png", "app-192.svg", "logo.png"] {
        app.get(format!("/icons/{icon}")).await.assert_not_found();
    }
}

#[laravel::test(app = production_mode)]
async fn pwa_3_the_worker_and_offline_page_work_under_the_policy(app: Application) {
    let worker = app
        .get("/sw.js")
        .await
        .assert_ok()
        .assert_header("content-type", "text/javascript; charset=utf-8")
        .assert_header("cache-control", "no-cache")
        .text();
    // It keeps only the offline page and build files, never pages someone was signed in to.
    assert!(worker.contains("'/offline'") && worker.contains("'/build/assets/'"));

    app.get("/")
        .await
        .assert_header_contains("content-security-policy", "worker-src 'self';");

    let offline = app
        .get("/offline")
        .await
        .assert_ok()
        .assert_header_contains("content-security-policy", "style-src 'self' 'nonce-")
        .text();
    assert!(offline.contains("You're offline"));
    assert!(offline.contains("<style nonce=\"") && !offline.contains("<style nonce=\"\""));
    assert!(!offline.contains("<script"));
}

#[laravel::test]
async fn pwa_the_manifest_is_linked_from_every_page(app: Application) {
    let html = app.get("/").await.text();
    assert!(html.contains(r#"<link rel="manifest" href="/manifest.webmanifest">"#));
}

fn switched_off() -> Application {
    app::testing::with_module("web_app", false).create()
}

#[laravel::test(app = switched_off)]
async fn pwa_switched_off_the_site_is_a_plain_website(app: Application) {
    app.get("/manifest.webmanifest").await.assert_not_found();
    app.get("/sw.js").await.assert_not_found();
    assert!(!app.get("/").await.text().contains("manifest.webmanifest"));
}
