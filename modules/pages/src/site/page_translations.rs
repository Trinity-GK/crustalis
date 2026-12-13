//! A page in one of its translated languages, at `/{locale}/pages/{path}`.

use laravel::auth::Auth;
use laravel::prelude::*;

use crate::models::{Page as CmsPage, PagePolicy, PageTranslation};
use crate::site::pages;
use crate::support::content_types::{self, ContentType};
use cms_kernel::models::User;

pub async fn show(auth: Auth<User>, Params((locale, path)): Params<(String, String)>) -> laravel::Result<Response> {
    serve(auth, &content_types::PAGE, &locale, &path).await
}

/// A translation of an item of `kind`, at `/{locale}/{prefix}/{path}`.
pub async fn serve(auth: Auth<User>, kind: &ContentType, locale: &str, path: &str) -> laravel::Result<Response> {
    let slug = pages::last_segment(path);
    let translation = PageTranslation::query()
        .filter(
            PageTranslation::site_id.eq(cms_kernel::support::sites::current_id())
                & PageTranslation::locale.eq(locale)
                & PageTranslation::slug.eq(slug),
        )
        .first()
        .await?;
    let Some(translation) = translation else {
        return pages::moved(locale, slug).await;
    };

    let page = CmsPage::on_site().find_or_fail(translation.page_id).await?;
    if !auth.can(PagePolicy::view, &page).await? {
        return pages::moved(locale, slug).await;
    }
    if !content_types::is_served(content_types::of(&page)) {
        laravel::abort!(404);
    }

    if path != translation.address() || content_types::of(&page).key != kind.key {
        return Ok(Redirect::to(page.url_in(locale, translation.address()))
            .permanent()
            .into_response());
    }

    Ok(pages::render(page, Some(&translation)).await?.into_response())
}
