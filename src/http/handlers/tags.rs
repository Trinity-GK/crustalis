//! `/tags/{slug}`: the live pages filed under a tag, newest first.

use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::http::handlers::home;
use crate::models::Tag;
use crate::support::{content_cache, i18n, seo};

pub const PAGES: u64 = 50;

pub async fn show(Params(slug): Params<String>) -> laravel::Result<Response> {
    let tag = live_tag(&slug).await?;
    let locale = i18n::current();

    let pages = content_cache::remember(&format!("tag:{}:{locale}", tag.id), async || {
        laravel::Result::Ok(serde_json::to_value(home::latest(Some(&tag), &locale, PAGES).await?)?)
    })
    .await?;

    seo::describe(&tag.name, None).await?;
    seo::tag_feed(&tag);

    Ok(inertia::render("tags/Show", props! { "tag" => tag.link(), pages }).into_response())
}

/// The tag at `slug`, if any live page carries it; otherwise `404`, so empty tags aren't indexed.
pub async fn live_tag(slug: &str) -> laravel::Result<Tag> {
    match Tag::in_use().filter(Tag::slug.eq(slug)).first().await? {
        Some(tag) => Ok(tag),
        None => laravel::abort!(404),
    }
}
