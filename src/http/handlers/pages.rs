use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::{LocalizedPage, Page as CmsPage, PagePolicy, PageRedirect, PageTranslation, User};
use crate::support::{content_cache, markdown, responsive_images, seo};

/// A language the page can be read in, for the language links and `hreflang` tags.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, rename = "PageAlternate")]
pub struct Alternate {
    locale: String,
    url: String,
}

/// What it costs to show a page: its Markdown rendered and sanitized, and its other languages.
#[derive(Serialize, Deserialize)]
struct Rendered {
    body_html: String,
    alternates: Vec<Alternate>,
}

pub async fn show(auth: Auth<User>, Params(slug): Params<String>) -> laravel::Result<Response> {
    let Some(page) = CmsPage::first_where(CmsPage::slug.eq(&slug)).await? else {
        return moved("", &slug).await;
    };

    // A draft may sit at an address a live page used to have: visitors still follow the redirect.
    if !auth.can(PagePolicy::view, &page).await? {
        return moved("", &slug).await;
    }

    Ok(render(page, None).await?.into_response())
}

/// An address a page used to have: a permanent redirect to where it lives now, so old links and
/// search results keep working. Otherwise a 404.
pub async fn moved(locale: &str, slug: &str) -> laravel::Result<Response> {
    match PageRedirect::target(locale, slug).await? {
        Some(path) => Ok(Redirect::to(path).permanent().into_response()),
        None => laravel::abort!(404),
    }
}

/// Renders `page` in its original language, or in the language of `translation`.
pub async fn render(original: CmsPage, translation: Option<&PageTranslation>) -> laravel::Result<Page> {
    let page = match translation {
        Some(translation) => LocalizedPage::translated(original.clone(), translation),
        None => LocalizedPage::original(original.clone()),
    };

    seo::describe(&page.page.title, page.page.excerpt.as_deref()).await?;
    match page.page.is_published() && !page.page.is_trashed() {
        true => seo::describe_article(&page).await?,
        false => seo::hide_from_search(),
    }

    // Live pages are the same for every reader, so they're cached; drafts (seen only by staff
    // previewing them) are always rendered fresh...
    let rendered = match page.page.is_published() && !page.page.is_trashed() {
        true => {
            let key = format!("page:{}:{}", page.page.id, page.locale);
            content_cache::remember(&key, async || build(&original, &page).await).await?
        }
        false => build(&original, &page).await?,
    };

    Ok(inertia::render(
        "pages/Show",
        props! { page, "alternates" => rendered.alternates, "bodyHtml" => rendered.body_html },
    ))
}

/// `original` is the page as stored, in its own language; `page` is what this reader gets.
async fn build(original: &CmsPage, page: &LocalizedPage) -> laravel::Result<Rendered> {
    let translations = PageTranslation::of(original).await?;

    let alternates = std::iter::once(LocalizedPage::original(original.clone()))
        .chain(
            translations
                .iter()
                .map(|translation| LocalizedPage::translated(original.clone(), translation)),
        )
        .map(|version| Alternate {
            locale: version.locale,
            url: version.url,
        })
        .collect();

    Ok(Rendered {
        body_html: responsive_images::enhance(&markdown::to_safe_html(&page.page.body)).await?,
        alternates,
    })
}
