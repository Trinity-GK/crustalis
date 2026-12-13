//! The blog: `/blog` lists the newest posts, `/blog/{slug}` shows one (see `docs/content-types.md`).

use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::site::{home, page_translations, pages};
use cms_kernel::models::User;
use cms_kernel::support::content_types::POST;
use cms_kernel::support::{content_cache, i18n, seo};

/// How many posts the list shows; older ones stay reachable from search, tags and the sitemap.
const LISTED: u64 = 50;

pub async fn index() -> laravel::Result<Page> {
    let locale = i18n::current();
    seo::describe(&i18n::trans("Blog"), None).await?;

    let posts = content_cache::remember(&format!("posts:{locale}"), async || {
        laravel::Result::Ok(serde_json::to_value(home::latest_of(&POST, &locale, LISTED).await?)?)
    })
    .await?;

    Ok(inertia::render("posts/Index", props! { posts }))
}

pub async fn show(auth: Auth<User>, Params(path): Params<String>) -> laravel::Result<Response> {
    pages::serve(auth, &POST, &path).await
}

/// `/{locale}/blog/{slug}`: a post in one of its translated languages.
pub async fn translated(
    auth: Auth<User>,
    Params((locale, path)): Params<(String, String)>,
) -> laravel::Result<Response> {
    page_translations::serve(auth, &POST, &locale, &path).await
}
