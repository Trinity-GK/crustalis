use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::models::{LocalizedPage, Page as CmsPage, PagePolicy, PageTranslation, User};
use crate::support::markdown;

/// A language the page can be read in, for the language links and `hreflang` tags.
#[derive(Serialize)]
pub struct Alternate {
    locale: String,
    url: String,
}

pub async fn show(auth: Auth<User>, page: CmsPage) -> laravel::Result<Page> {
    auth.authorize(PagePolicy::view, &page).await?;

    let translations = PageTranslation::of(&page).await?;

    render(page, None, &translations)
}

/// Renders `page` in its original language, or in the language of `translation`.
pub fn render(
    page: CmsPage,
    translation: Option<&PageTranslation>,
    translations: &[PageTranslation],
) -> laravel::Result<Page> {
    let original = LocalizedPage::original(page.clone());
    let alternates: Vec<Alternate> = std::iter::once(original.clone())
        .chain(
            translations
                .iter()
                .map(|translation| LocalizedPage::translated(page.clone(), translation)),
        )
        .map(|version| Alternate {
            locale: version.locale,
            url: version.url,
        })
        .collect();

    let page = match translation {
        Some(translation) => LocalizedPage::translated(page, translation),
        None => original,
    };
    let body_html = markdown::to_safe_html(&page.page.body);

    Ok(inertia::render(
        "pages/Show",
        props! { page, alternates, "bodyHtml" => body_html },
    ))
}
