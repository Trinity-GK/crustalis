//! `/preview/{token}`: a page's current draft for anyone holding a preview link, no account needed.
//! A wrong, expired or revoked token is a plain 404, the same as a page that doesn't exist.

use laravel::prelude::*;

use crate::http::handlers::pages;
use crate::models::{Page as CmsPage, PagePreview};

pub async fn show(Params(token): Params<String>) -> laravel::Result<Response> {
    let Some(preview) = PagePreview::open(&token).await? else {
        laravel::abort!(404);
    };
    let Some(page) = CmsPage::on_site()
        .find(preview.page_id)
        .await?
        .filter(|page| !page.is_trashed())
    else {
        laravel::abort!(404);
    };

    Ok(pages::render_preview(page)
        .await?
        .into_response()
        .with_header("cache-control", "no-store, private")
        .with_header("x-robots-tag", "noindex, nofollow"))
}
