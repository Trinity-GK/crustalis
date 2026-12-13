//! A page in one of its translated languages, at `/{locale}/pages/{path}`. The first part of the
//! address is the language's name in addresses (`support::addresses`): its code unless a module
//! names it otherwise.

use laravel::auth::Auth;
use laravel::prelude::*;

use crate::models::{Page as CmsPage, PagePolicy, PageTranslation};
use crate::site::pages;
use crate::support::addresses;
use crate::support::content_types::{self, ContentType};
use cms_kernel::models::User;
use cms_kernel::support::i18n;

pub async fn show(auth: Auth<User>, Params((locale, path)): Params<(String, String)>) -> laravel::Result<Response> {
    serve(auth, &content_types::PAGE, &locale, &path).await
}

/// A translation of an item of `kind`, at `/{segment}/{prefix}/{path}`. A segment naming the
/// default language serves the original; a language's old name (its code, after a module renamed
/// it) redirects to its current one.
pub async fn serve(auth: Auth<User>, kind: &ContentType, segment: &str, path: &str) -> laravel::Result<Response> {
    let Some(locale) = addresses::locale_of(segment) else {
        laravel::abort!(404);
    };
    if locale == i18n::locales().content_default() {
        return pages::serve_original(auth, kind, path, Some(segment)).await;
    }
    if addresses::segment(&locale).as_deref() != Some(segment) {
        return Ok(Redirect::to(kind.path(&locale, path)).permanent().into_response());
    }
    let locale = locale.as_str();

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
