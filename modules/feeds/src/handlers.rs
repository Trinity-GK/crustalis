//! The feeds: the newest live pages of the site, or of one tag.

use laravel::prelude::*;

use cms_kernel::http::handlers::{home, tags};
use cms_kernel::support::{content_cache, i18n, settings};

use crate::atom;

/// `/feed.xml`
pub async fn site() -> laravel::Result<Response> {
    let locale = i18n::current();
    let xml = content_cache::remember(&format!("feed:{locale}"), async || {
        let site = settings::current().await?;
        let pages = home::latest(None, &locale, atom::ENTRIES).await?;

        laravel::Result::Ok(atom::atom(&site.site_name, "/feed.xml", "/", &pages))
    })
    .await?;

    Ok(atom_response(xml))
}

/// `/tags/{slug}/feed.xml`
pub async fn tag(Params(slug): Params<String>) -> laravel::Result<Response> {
    let tag = tags::live_tag(&slug).await?;
    let locale = i18n::current();

    let xml = content_cache::remember(&format!("tag-feed:{}:{locale}", tag.id), async || {
        let site = settings::current().await?;
        let pages = home::latest(Some(&tag), &locale, atom::ENTRIES).await?;
        let link = tag.link();

        laravel::Result::Ok(atom::atom(
            &format!("{} · {}", tag.name, site.site_name),
            &format!("{}/feed.xml", link.url),
            &link.url,
            &pages,
        ))
    })
    .await?;

    Ok(atom_response(xml))
}

fn atom_response(xml: String) -> Response {
    xml.into_response()
        .with_header("content-type", "application/atom+xml; charset=utf-8")
        .with_header("cache-control", "public, max-age=900")
}
