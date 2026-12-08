//! A page in one of its translated languages, at `/{locale}/pages/{slug}`.

use laravel::auth::Auth;
use laravel::prelude::*;

use crate::http::handlers::pages;
use crate::models::{Page as CmsPage, PagePolicy, PageTranslation, User};

pub async fn show(auth: Auth<User>, Params((locale, slug)): Params<(String, String)>) -> laravel::Result<Response> {
    let translation = PageTranslation::query()
        .filter(PageTranslation::locale.eq(&locale) & PageTranslation::slug.eq(&slug))
        .first()
        .await?;
    let Some(translation) = translation else {
        return pages::moved(&locale, &slug).await;
    };

    let page = CmsPage::find_or_fail(translation.page_id).await?;
    if !auth.can(PagePolicy::view, &page).await? {
        return pages::moved(&locale, &slug).await;
    }

    Ok(pages::render(page, Some(&translation)).await?.into_response())
}
