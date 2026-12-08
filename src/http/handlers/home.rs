use laravel::inertia::{self, Page, props};

use crate::models::{LocalizedPage, Page as CmsPage, PageTranslation, Tag};
use crate::support::{content_cache, i18n, seo};

pub async fn show() -> laravel::Result<Page> {
    let locale = i18n::current();
    seo::describe("", None).await?;
    seo::describe_site().await?;

    let pages = content_cache::remember(&format!("home-pages:{locale}"), async || {
        laravel::Result::Ok(serde_json::to_value(latest(None, &locale, 20).await?)?)
    })
    .await?;

    Ok(inertia::render("Home", props! { pages }))
}

/// The newest live pages (under `tag`, if given), each in `locale` when it has that translation.
pub async fn latest(tag: Option<&Tag>, locale: &str, limit: u64) -> laravel::Result<Vec<LocalizedPage>> {
    let mut query = CmsPage::live();
    if let Some(tag) = tag {
        query = query.has_where(CmsPage::tags, Tag::id.eq(tag.id));
    }
    let pages = query
        .order_by(CmsPage::published_at.desc())
        .order_by(CmsPage::id.desc())
        .limit(limit)
        .get()
        .await?;

    let ids: Vec<u64> = pages.iter().map(|page| page.id).collect();
    let translations = PageTranslation::query()
        .filter(PageTranslation::locale.eq(locale) & PageTranslation::page_id.is_in(ids))
        .get()
        .await?;

    Ok(pages
        .into_iter()
        .map(|page| LocalizedPage::best(page, &translations, locale))
        .collect())
}
