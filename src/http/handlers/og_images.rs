//! Link-preview images (`og:image`): `/og/site.png` for the site and `/og/pages/{page}/card.png` for
//! each live page, drawn by `support::og_images`. Addresses carry the page's last change (`?v=`), so
//! they can be cached for a day without showing an old title for long.

use laravel::prelude::*;

use crate::models::{LocalizedPage, Page, PageTranslation};
use crate::support::og_images::{self, Card};
use crate::support::settings;

#[laravel::query]
pub struct CardQuery {
    #[validate(max_length(10))]
    locale: Option<String>,
}

pub async fn site() -> laravel::Result<Response> {
    let site = settings::current().await?;
    let tagline = Some(site.tagline.as_str()).filter(|tagline| !tagline.trim().is_empty());

    png(&site.site_name, &site.site_name, tagline).await
}

pub async fn page(page: Page, Query(query): Query<CardQuery>) -> laravel::Result<Response> {
    if !page.is_live() {
        laravel::abort!(404);
    }

    let translation = match query.locale.as_deref() {
        Some(locale) => {
            PageTranslation::query()
                .filter(PageTranslation::page_id.eq(page.id) & PageTranslation::locale.eq(locale))
                .first()
                .await?
        }
        None => None,
    };
    let page = match &translation {
        Some(translation) => LocalizedPage::translated(page, translation),
        None => LocalizedPage::original(page),
    };

    let site = settings::current().await?;
    png(&page.page.title, &site.site_name, page.page.excerpt.as_deref()).await
}

async fn png(title: &str, site_name: &str, detail: Option<&str>) -> laravel::Result<Response> {
    let (title, site_name, detail) = (title.to_owned(), site_name.to_owned(), detail.map(str::to_owned));
    let bytes = tokio::task::spawn_blocking(move || {
        og_images::render(&Card {
            title: &title,
            site_name: &site_name,
            detail: detail.as_deref(),
        })
    })
    .await?
    .map_err(laravel::Error::msg)?;

    Ok(bytes
        .into_response()
        .with_header("content-type", "image/png")
        .with_header("cache-control", "public, max-age=86400"))
}
