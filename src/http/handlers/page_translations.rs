//! A page in one of its translated languages, at `/{locale}/pages/{slug}`.

use laravel::auth::Auth;
use laravel::inertia::Page;
use laravel::prelude::*;

use crate::http::handlers::pages;
use crate::models::{Page as CmsPage, PagePolicy, PageTranslation, User};

pub async fn show(auth: Auth<User>, Params((locale, slug)): Params<(String, String)>) -> laravel::Result<Page> {
    let translation = PageTranslation::query()
        .filter(PageTranslation::locale.eq(&locale) & PageTranslation::slug.eq(&slug))
        .first_or_fail()
        .await?;

    let page = CmsPage::find_or_fail(translation.page_id).await?;
    auth.authorize(PagePolicy::view, &page).await?;

    let translations = PageTranslation::of(&page).await?;

    pages::render(page, Some(&translation), &translations)
}
