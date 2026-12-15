//! The `<title>` and description crawlers and link previews see. They read the server's HTML and
//! never run JavaScript, so public handlers set these here; `SeoHead.vue` then keeps the tab in sync
//! with the same `Page · Site name` format as visitors navigate.

use laravel::head::{self, Head};

use crate::config::cms::Cms;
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

    let mut page = Head::new().exact_title(full_title);
    if !description.is_empty() {
        page = page.description(description.chars().take(300).collect::<String>());
    }

    head::merge(page);

    Ok(())
}

/// The current site's address for absolute URLs: the default site's is `SITE_URL`, else `APP_URL`;
/// another site's is its first host name (`sites::url_of`).
pub fn site_base() -> String {
    crate::support::sites::known_address(crate::support::sites::current_id())
        .unwrap_or_else(|| site_base_in(&laravel::config()))
}

/// The default site's address from the given configuration, for code that runs while the app starts.
pub fn site_base_in(config: &laravel::config::Config) -> String {
    config
        .section::<Cms>()
        .site_url
        .clone()
        .filter(|url| !url.trim().is_empty())
        .unwrap_or_else(|| config.app.url.to_string())
        .trim_end_matches('/')
        .to_owned()
}

/// Whether a module draws share cards, so a page without its own share image still gets one.
pub fn draws_share_cards() -> bool {
    crate::modules::share_image().is_some()
}

/// Keeps a page out of search engines (drafts previewed by staff).
pub fn hide_from_search() {
    head::merge(Head::new().hidden_from_robots());
}
