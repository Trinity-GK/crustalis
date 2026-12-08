//! `/feed.xml`: the newest live pages as an Atom feed.

use laravel::prelude::*;

use crate::http::handlers::home;
use crate::support::{content_cache, feeds, i18n, settings};

pub async fn show() -> laravel::Result<Response> {
    let locale = i18n::current();
    let xml = content_cache::remember(&format!("feed:{locale}"), async || {
        let site = settings::current().await?;
        let pages = home::latest(None, &locale, feeds::ENTRIES).await?;

        laravel::Result::Ok(feeds::atom(&site.site_name, "/feed.xml", "/", &pages))
    })
    .await?;

    Ok(atom_response(xml))
}

pub fn atom_response(xml: String) -> Response {
    xml.into_response()
        .with_header("content-type", "application/atom+xml; charset=utf-8")
        .with_header("cache-control", "public, max-age=900")
}
