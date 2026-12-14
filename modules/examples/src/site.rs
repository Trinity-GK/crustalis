//! The public site's example page (`EXAMPLES_ENABLED`): server rendering, SEO tags, prefetching
//! links, the visitor's time zone, Markdown with responsive images, and a public realtime channel.
//! Read it next to `resources/js/site/pages/Examples.vue` in this module.

use laravel::inertia::{self, Page, props};
use serde_json::json;

use cms_kernel::support::seo;
use cms_module_media::models::Media;
use cms_module_media::support::responsive_images;
use cms_module_pages::models::Page as CmsPage;
use cms_module_pages::support::markdown;

pub async fn index() -> laravel::Result<Page> {
    // Crawlers and link previews read the server's <head>: set the title and description here, where
    // they render without JavaScript (as `Examples · {app name}`). `<SiteLayout title>` only updates
    // the tab once Vue runs.
    seo::describe(
        "Examples",
        Some("Server rendering, SEO tags, prefetching, local time, responsive images and live updates."),
    )
    .await?;

    // The module's settings (Admin → Settings → Examples), with their defaults until saved.
    let settings = cms_kernel::modules::settings::of("examples".to_owned()).await?;

    // Not `links`: that name is taken by a shared prop every page gets.
    let pages = CmsPage::live()
        .order_by(CmsPage::published_at.desc())
        .limit(settings.number("recent_pages").clamp(1, 10) as u64)
        .get()
        .await?;
    let mut recent: Vec<serde_json::Value> = Vec::with_capacity(pages.len());
    for page in pages {
        // The module's own page fields (the Examples section of the page form).
        let fields = cms_module_pages::hooks::fields::of(page.id, "examples").await?;
        recent.push(json!({
            "title": page.title,
            "url": format!("/pages/{}", page.address()),
            "subtitle": fields.text("subtitle"),
            "featured": fields.toggle("featured"),
        }));
    }

    Ok(inertia::render(
        "Examples",
        props! {
            recent,
            "intro" => settings.text("intro"),
            "renderedAt" => laravel::now().timestamp(),
            "markdown" => sample_html().await?,
        },
    ))
}

/// Markdown rendered and sanitized on the server, the way page bodies are. A media-library image
/// in it gets `srcset`, `sizes`, its dimensions and lazy loading.
async fn sample_html() -> laravel::Result<String> {
    let image = match Media::query().order_by(Media::id.desc()).first().await? {
        Some(media) => format!("![{}]({})", media.alt.as_deref().unwrap_or(""), media.urls().large),
        None => "_Upload an image in the admin's media library to see a responsive image here._".to_owned(),
    };

    let source = format!(
        "## Rendered from Markdown\n\nBodies are **Markdown**, sanitized on the server: \
         <script>alert('stripped')</script> raw HTML never reaches the page.\n\n{image}\n"
    );

    responsive_images::enhance(&markdown::to_safe_html(&source)).await
}
