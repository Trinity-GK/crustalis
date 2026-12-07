use laravel::inertia::{self, Page, props};

use crate::models::{LocalizedPage, Page as CmsPage, PageTranslation};
use crate::support::i18n;

pub async fn show() -> laravel::Result<Page> {
    let pages = CmsPage::live()
        .order_by(CmsPage::published_at.desc())
        .order_by(CmsPage::id.desc())
        .limit(20)
        .get()
        .await?;

    let locale = i18n::current();
    let ids: Vec<u64> = pages.iter().map(|page| page.id).collect();
    let translations = PageTranslation::query()
        .filter(PageTranslation::locale.eq(&locale) & PageTranslation::page_id.is_in(ids))
        .get()
        .await?;

    let pages: Vec<LocalizedPage> = pages
        .into_iter()
        .map(|page| LocalizedPage::best(page, &translations, &locale))
        .collect();

    Ok(inertia::render("Home", props! { pages }))
}
