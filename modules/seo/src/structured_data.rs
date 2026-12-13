//! Structured data (JSON-LD) for search results: the site and who publishes it on the home page,
//! and an `Article` with its breadcrumb trail on each live page.

use laravel::head::schema::{Article, Breadcrumbs, Organization, WebSite};
use laravel::head::{self, Head};

use cms_kernel::http::handlers::pages::Crumb;
use cms_kernel::models::LocalizedPage;
use cms_kernel::support::seo::site_base;
use cms_kernel::support::settings;

/// Structured data (JSON-LD) for the home page: the site and who publishes it, for search results
/// that show the site's name.
pub async fn site() -> laravel::Result<()> {
    let site = settings::current().await?;
    let base = site_base();

    head::merge(
        Head::new()
            .schema(WebSite::new().name(&site.site_name).url(format!("{base}/")))
            .schema(Organization::new().name(&site.site_name).url(format!("{base}/"))),
    );

    Ok(())
}

/// Structured data for a live page: an `Article` (headline, description, dates, publisher) and its
/// breadcrumb trail, so search results can show the date and where the page sits on the site.
pub async fn article(page: &LocalizedPage, ancestors: &[Crumb]) -> laravel::Result<()> {
    let site = settings::current().await?;
    let base = site_base();
    let url = format!("{base}{}", page.url);

    // Search engines cut headlines at 110 characters.
    let mut article = Article::new()
        .headline(page.page.title.chars().take(110).collect::<String>())
        .url(&url)
        .date_modified(page.page.updated_at)
        .publisher(Organization::new().name(&site.site_name).url(format!("{base}/")));
    if let Some(excerpt) = page
        .page
        .excerpt
        .as_deref()
        .map(str::trim)
        .filter(|excerpt| !excerpt.is_empty())
    {
        article = article.description(excerpt);
    }
    if let Some(published_at) = page.page.published_at {
        article = article.date_published(published_at);
    }

    let mut breadcrumbs = Breadcrumbs::new().item(&site.site_name, format!("{base}/"));
    for crumb in ancestors {
        breadcrumbs = breadcrumbs.item(&crumb.title, format!("{base}{}", crumb.url));
    }

    head::merge(
        Head::new()
            .schema(article)
            .schema(breadcrumbs.item(&page.page.title, url)),
    );

    Ok(())
}
