use laravel::inertia::{self, Page, props};

use crate::models::{LocalizedPage, Page as CmsPage, PageTranslation};
use crate::support::{content_cache, i18n, seo};

pub async fn show() -> laravel::Result<Page> {
    let locale = i18n::current();
    seo::describe("", None).await?;
    seo::describe_site().await?;

    let pages = content_cache::remember(&format!("home-pages:{locale}"), async || latest(&locale).await).await?;

    Ok(inertia::render("Home", props! { pages }))
}

/// The newest published pages, each in `locale` when it has that translation.
async fn latest(locale: &str) -> laravel::Result<serde_json::Value> {
    let pages = CmsPage::live()
        .order_by(CmsPage::published_at.desc())
        .order_by(CmsPage::id.desc())
        .limit(20)
        .get()
        .await?;

    let ids: Vec<u64> = pages.iter().map(|page| page.id).collect();
    let translations = PageTranslation::query()
        .filter(PageTranslation::locale.eq(locale) & PageTranslation::page_id.is_in(ids))
        .get()
        .await?;

    let pages: Vec<LocalizedPage> = pages
        .into_iter()
        .map(|page| LocalizedPage::best(page, &translations, locale))
        .collect();

    Ok(serde_json::to_value(pages)?)
}
