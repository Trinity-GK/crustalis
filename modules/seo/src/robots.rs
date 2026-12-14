//! `/robots.txt`: what crawlers should leave alone, and where the sitemap is while the sitemap module
//! serves one.

use laravel::prelude::*;

use cms_kernel::modules::running;
use cms_kernel::support::seo::site_base;

pub async fn show() -> Response {
    let mut body =
        "User-agent: *\nDisallow: /dashboard\nDisallow: /settings\nDisallow: /impersonate\nDisallow: /api\n".to_owned();
    if running().iter().any(|module| module.name() == "sitemap") {
        body.push_str(&format!("\nSitemap: {}/sitemap.xml\n", site_base()));
    }

    body.into_response()
        .with_header("content-type", "text/plain; charset=utf-8")
        .with_header("cache-control", "public, max-age=86400")
}
