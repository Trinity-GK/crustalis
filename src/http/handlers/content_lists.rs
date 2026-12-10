//! The site's addresses for the content types modules add (`Module::content_types`): `/{prefix}`
//! lists the newest items, `/{prefix}/{slug}` and `/{locale}/{prefix}/{slug}` show one. Which type
//! is found by the address's prefix. The core's posts have their own (`posts.rs`).

use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::{home, page_translations, pages};
use crate::models::User;
use crate::support::content_types::{self, ContentType};
use crate::support::{content_cache, i18n, seo};

/// How many items the list shows; older ones stay reachable from search, tags and the sitemap.
const LISTED: u64 = 50;

pub async fn index(request: Request) -> laravel::Result<Page> {
    let kind = kind_at(&request, 0)?;
    let locale = i18n::current();
    let title = i18n::trans(kind.plural);
    seo::describe(&title, None).await?;

    let items = content_cache::remember(&format!("list:{}:{locale}", kind.key), async || {
        laravel::Result::Ok(serde_json::to_value(home::latest_of(kind, &locale, LISTED).await?)?)
    })
    .await?;

    Ok(inertia::render("entries/Index", props! { title, items }))
}

pub async fn show(auth: Auth<User>, Params(path): Params<String>, request: Request) -> laravel::Result<Response> {
    pages::serve(auth, kind_at(&request, 0)?, &path).await
}

pub async fn translated(
    auth: Auth<User>,
    Params((locale, path)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    page_translations::serve(auth, kind_at(&request, 1)?, &locale, &path).await
}

/// The type whose prefix is the address's `segment`th part.
fn kind_at(request: &Request, segment: usize) -> laravel::Result<&'static ContentType> {
    let prefix = request
        .path()
        .trim_start_matches('/')
        .split('/')
        .nth(segment)
        .unwrap_or_default();

    content_types::from_modules()
        .into_iter()
        .find(|kind| kind.prefix == prefix)
        .ok_or_else(|| laravel::abort(404))
}
