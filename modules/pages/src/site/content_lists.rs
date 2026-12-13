//! The site's addresses for the content types modules add (`PageHooks::content_types`) and the ones
//! the site defines in the admin (`content_model`): `/{prefix}` lists the newest items,
//! `/{prefix}/{slug}` and `/{locale}/{prefix}/{slug}` show one. Which type is found by the
//! address's prefix. The core's posts have their own (`posts.rs`).
//!
//! Modules' types get routes when the app starts. Defined types come and go while it runs, so the
//! web routes' fallback (`defined`) serves them, after every route has had its chance.

use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::site::{home, page_translations, pages};
use cms_kernel::models::User;
use cms_kernel::support::content_types::{self, ContentType};
use cms_kernel::support::{content_cache, i18n, seo};

/// How many items the list shows; older ones stay reachable from search, tags and the sitemap.
const LISTED: u64 = 50;

pub async fn index(request: Request) -> laravel::Result<Page> {
    list(kind_at(&request, 0)?).await
}

async fn list(kind: &'static ContentType) -> laravel::Result<Page> {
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

/// The fallback: a defined type's list, item or translated item, or else the site's 404.
pub async fn defined(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let readable = matches!(request.method().as_str(), "GET" | "HEAD");
    if !readable || !cms_kernel::config::cms::AppRole::current().serves_site() {
        return Err(laravel::abort(404));
    }

    let path = request.path().trim_matches('/').to_owned();
    let segments: Vec<&str> = path.splitn(3, '/').collect();
    let defined = |prefix: &str| {
        cms_kernel::support::content_model::here()
            .iter()
            .copied()
            .find(|kind| kind.prefix == prefix)
    };

    match segments.as_slice() {
        [prefix] => match defined(prefix) {
            Some(kind) => Ok(list(kind).await?.into_response()),
            None => Err(laravel::abort(404)),
        },
        [prefix, rest @ ..] if let Some(kind) = defined(prefix) => pages::serve(auth, kind, &rest.join("/")).await,
        [locale, prefix, rest] if let Some(kind) = defined(prefix) => {
            page_translations::serve(auth, kind, locale, rest).await
        }
        _ => Err(laravel::abort(404)),
    }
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
