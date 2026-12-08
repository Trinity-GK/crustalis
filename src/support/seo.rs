//! The `<title>` and description crawlers and link previews see. They read the server's HTML and
//! never run JavaScript, so public handlers set these here; `SeoHead.vue` then keeps the tab in sync
//! with the same `Page · Site name` format as visitors navigate.

use laravel::head::schema::{Article, Breadcrumbs, Organization, WebSite};
use laravel::head::{self, Feed, Head};

use crate::config::cms::Cms;
use crate::http::handlers::pages::Crumb;
use crate::models::{LocalizedPage, Media, Tag};
use crate::support::settings;

/// Sets the page's title (`title · site name`, or just the site name when `title` is empty) and
/// description (falling back to the site's tagline).
pub async fn describe(title: &str, description: Option<&str>) -> laravel::Result<()> {
    let site = settings::current().await?;

    let title = title.trim();
    let full_title = match title.is_empty() || title == site.site_name {
        true => site.site_name.clone(),
        false => format!("{title} · {}", site.site_name),
    };

    let description = description
        .map(str::trim)
        .filter(|description| !description.is_empty())
        .unwrap_or(&site.tagline);

    let mut page = Head::new()
        .exact_title(full_title)
        .feed(Feed::atom("/feed.xml").title(site.site_name.clone()));
    if !description.is_empty() {
        page = page.description(description.chars().take(300).collect::<String>());
    }

    head::merge(page);

    Ok(())
}

/// Structured data (JSON-LD) for the home page: the site and who publishes it, for search results
/// that show the site's name.
pub async fn describe_site() -> laravel::Result<()> {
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
pub async fn describe_article(page: &LocalizedPage, ancestors: &[Crumb]) -> laravel::Result<()> {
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

/// The public site's address for absolute URLs: `SITE_URL`, else `APP_URL`.
pub fn site_base() -> String {
    let config = laravel::config();

    config
        .section::<Cms>()
        .site_url
        .clone()
        .filter(|url| !url.trim().is_empty())
        .unwrap_or_else(|| config.app.url.to_string())
        .trim_end_matches('/')
        .to_owned()
}

/// Keeps a page out of search engines (drafts previewed by staff).
/// Offers a tag's own feed alongside the site's.
pub fn tag_feed(tag: &Tag) {
    head::merge(Head::new().feed(Feed::atom(format!("/tags/{}/feed.xml", tag.slug)).title(tag.name.clone())));
}

pub fn hide_from_search() {
    head::merge(Head::new().hidden_from_robots());
}

/// What search engines and link previews get for a page: its own overrides where set, else the
/// title, the excerpt and the generated `/og/` card.
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PageSeo {
    pub title: String,
    pub description: Option<String>,
    /// A path or URL to the share image.
    pub image: String,
    pub noindex: bool,
}

pub async fn page_seo(page: &LocalizedPage) -> laravel::Result<PageSeo> {
    let own = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };

    let image = match page.page.seo_image_id {
        Some(id) => Media::find(id)
            .await?
            .filter(Media::is_image)
            .map(|media| media.urls().large),
        None => None,
    };

    Ok(PageSeo {
        title: own(&page.page.seo_title).unwrap_or_else(|| page.page.title.clone()),
        description: own(&page.page.seo_description).or_else(|| own(&page.page.excerpt)),
        image: image.unwrap_or_else(|| {
            format!(
                "/og/pages/{}/card.png?locale={}&v={}",
                page.page.id,
                page.locale,
                page.page.updated_at.as_second()
            )
        }),
        noindex: page.page.noindex || !page.page.is_live(),
    })
}

/// A share image must be an image in the media library.
pub async fn check_share_image(id: Option<u64>) -> laravel::Result<()> {
    if let Some(id) = id
        && !Media::find(id).await?.is_some_and(|media| media.is_image())
    {
        laravel::validation::invalid!(seo_image_id => "Choose an image from the media library.");
    }

    Ok(())
}

/// The chosen share image's thumbnail, for the admin form.
pub async fn share_image_thumb(id: Option<u64>) -> laravel::Result<Option<String>> {
    Ok(match id {
        Some(id) => Media::find(id).await?.map(|media| media.urls().thumb),
        None => None,
    })
}
