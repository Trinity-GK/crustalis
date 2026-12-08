//! `/tags/{slug}/feed.xml`: one tag's newest live pages as an Atom feed.

use laravel::prelude::*;

use crate::http::handlers::{feeds, home, tags};
use crate::support::{content_cache, feeds as atom, i18n, settings};

pub async fn show(Params(slug): Params<String>) -> laravel::Result<Response> {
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

    Ok(feeds::atom_response(xml))
}
