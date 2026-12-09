//! The site as an installable web app: a manifest, icons drawn from the site name, and a service
//! worker that shows `/offline` when a page can't be reached.
//!
//! The worker never stores pages, only the offline page and the hashed build files, so nothing
//! personal is kept on the device and signing out leaves nothing behind.

use laravel::prelude::*;
use laravel::view;
use serde_json::json;

use cms_kernel::support::i18n::{self, LocaleConfig};
use cms_kernel::support::og_images;
use cms_kernel::support::settings;

/// Icon sizes: the two the manifest needs, and Apple's home-screen size.
const ICON_SIZES: [u32; 3] = [180, 192, 512];
const THEME_COLOR: &str = "#0f172a";

pub async fn manifest() -> laravel::Result<Response> {
    let site = settings::current().await?;
    let icons: Vec<_> = [192, 512]
        .into_iter()
        .map(|size| {
            json!({
                "src": format!("/icons/app-{size}.png"),
                "sizes": format!("{size}x{size}"),
                "type": "image/png",
                "purpose": "any maskable",
            })
        })
        .collect();

    let manifest = json!({
        "name": site.site_name,
        "short_name": site.site_name.chars().take(12).collect::<String>(),
        "description": site.tagline,
        "lang": laravel::config().section::<LocaleConfig>().content_default(),
        "start_url": "/",
        "scope": "/",
        "display": "standalone",
        "background_color": "#ffffff",
        "theme_color": THEME_COLOR,
        "icons": icons,
    });

    Ok(manifest
        .to_string()
        .into_response()
        .with_header("content-type", "application/manifest+json")
        .with_header("cache-control", "public, max-age=3600"))
}

pub async fn icon(Params(icon): Params<String>) -> laravel::Result<Response> {
    let size = icon
        .strip_prefix("app-")
        .and_then(|rest| rest.strip_suffix(".png"))
        .and_then(|size| size.parse::<u32>().ok())
        .filter(|size| ICON_SIZES.contains(size));
    let Some(size) = size else {
        laravel::abort!(404);
    };

    let site_name = settings::current().await?.site_name.clone();
    let bytes = tokio::task::spawn_blocking(move || og_images::app_icon(&site_name, size))
        .await?
        .map_err(laravel::Error::msg)?;

    Ok(bytes
        .into_response()
        .with_header("content-type", "image/png")
        .with_header("cache-control", "public, max-age=86400"))
}

/// Served from the root so it may control the whole site, and never cached by the browser, so a
/// new version takes over on the next visit.
pub async fn service_worker() -> Response {
    include_str!("sw.js")
        .into_response()
        .with_header("content-type", "text/javascript; charset=utf-8")
        .with_header("cache-control", "no-cache")
}

/// A self-contained page (no scripts or other files) that the worker keeps for when the network is gone.
pub async fn offline() -> Response {
    let nonce = view::csp_nonce().unwrap_or_default();
    let locale = i18n::current();
    let title = escape(&i18n::trans("You're offline"));
    let message = escape(&i18n::trans(
        "This page can't be reached without a connection. Check it and try again.",
    ));
    let retry = escape(&i18n::trans("Try again"));

    format!(
        r#"<!DOCTYPE html>
<html lang="{locale}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark">
<title>{title}</title>
<style nonce="{nonce}">
body {{ margin: 0; min-height: 100vh; display: grid; place-items: center; font-family: system-ui, sans-serif; background: #fff; color: #0f172a; }}
main {{ max-width: 28rem; padding: 2rem; text-align: center; }}
h1 {{ font-size: 1.5rem; margin: 0 0 .75rem; }}
p {{ color: #475569; line-height: 1.6; margin: 0 0 1.5rem; }}
a {{ display: inline-block; padding: .6rem 1.2rem; border-radius: .5rem; background: {THEME_COLOR}; color: #fff; text-decoration: none; }}
@media (prefers-color-scheme: dark) {{ body {{ background: #020617; color: #f8fafc; }} p {{ color: #94a3b8; }} a {{ background: #f8fafc; color: #0f172a; }} }}
</style>
</head>
<body>
<main>
<h1>{title}</h1>
<p>{message}</p>
<a href="/">{retry}</a>
</main>
</body>
</html>
"#,
        locale = escape(&locale),
    )
    .into_response()
    .with_header("content-type", "text/html; charset=utf-8")
    .with_header("cache-control", "no-cache")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
