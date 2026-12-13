use laravel::inertia::{self, Page, props};

use cms_kernel::models::{LocalizedPage, Page as CmsPage, PageTranslation, Tag};
use cms_kernel::support::content_types::ContentType;
use cms_kernel::support::{content_cache, i18n, seo};
use laravel::db::Builder;

pub async fn show() -> laravel::Result<Page> {
    let locale = i18n::current();
    seo::describe("", None).await?;
    cms_kernel::pages::describe_page(None, &[]).await?;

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
    newest(query, locale, limit).await
}

/// The newest live items of `kind`, each in `locale` when it has that translation.
pub async fn latest_of(kind: &ContentType, locale: &str, limit: u64) -> laravel::Result<Vec<LocalizedPage>> {
    newest(
        CmsPage::live().filter(CmsPage::content_type.eq(kind.key)),
        locale,
        limit,
    )
    .await
}

async fn newest(query: Builder<CmsPage>, locale: &str, limit: u64) -> laravel::Result<Vec<LocalizedPage>> {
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
