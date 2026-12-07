//! The `<title>` and description crawlers and link previews see. They read the server's HTML and
//! never run JavaScript, so public handlers set these here; `SeoHead.vue` then keeps the tab in sync
//! with the same `Page · Site name` format as visitors navigate.

use laravel::head::{self, Head};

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

/// Keeps a page out of search results (drafts previewed by staff).
pub fn hide_from_search() {
    head::merge(Head::new().hidden_from_robots());
}
