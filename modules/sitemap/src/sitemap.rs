//! `/sitemap.xml`: every page the running modules serve to visitors
//! ([`public_pages`](cms_kernel::modules::public_pages)) that staff didn't leave out, and the
//! addresses they added. A page in several languages is listed in each, each pointing at the
//! others with `hreflang`. Kept for a few minutes, and built again at once when page content,
//! staff's choices or the build change.

use std::collections::HashSet;

use laravel::cache;
use laravel::prelude::*;

use cms_kernel::modules::{PublicPage, public_pages};
use cms_kernel::support::seo::site_base;
use cms_kernel::support::{builds, content_cache, sites};

use crate::choices::Choices;

/// The sitemap protocol's limit on addresses in one file.
pub const LARGEST: usize = 50_000;

/// How long a built sitemap is kept. Pages content changes reach it at once; other modules' pages,
/// such as a new bookings service, within this.
const KEPT_MINUTES: i64 = 10;

pub async fn show() -> laravel::Result<Response> {
    let version: i64 = cache::get(&content_cache::version_key()).await?.unwrap_or(0);
    let key = format!("sitemap:{}:{version}:{}", sites::current_id(), builds::binary());
    let xml: String = cache::remember(&key, KEPT_MINUTES.minutes(), build).await?;

    Ok(xml
        .into_response()
        .with_header("content-type", "application/xml; charset=utf-8")
        .with_header("cache-control", "public, max-age=3600"))
}

/// The pages the sitemap lists, in the modules' order, each address once.
pub async fn listed() -> laravel::Result<Vec<PublicPage>> {
    let choices = Choices::of_site().await?;
    let filter = choices.filter();
    let mut seen = HashSet::new();
    let mut pages = Vec::new();
    for (module, page) in public_pages::all().await? {
        if filter.lists(module, &page.group, &page.key) && seen.insert(page.path.clone()) {
            pages.push(page);
        }
    }
    for path in &choices.extra {
        if seen.insert(path.clone()) {
            pages.push(PublicPage::new(path.clone(), path.clone(), "Added by hand"));
        }
    }
    Ok(pages)
}

async fn build() -> laravel::Result<String> {
    let base = site_base();
    let mut xml = String::from(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    xml.push_str(
        "\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n",
    );

    let mut count = 0;
    'pages: for page in listed().await? {
        let lastmod = page
            .updated_at
            .map(|updated| format!("<lastmod>{}</lastmod>", updated.strftime("%Y-%m-%d")))
            .unwrap_or_default();
        let versions = match page.languages.is_empty() {
            true => vec![(String::new(), page.path.clone())],
            false => page.languages.clone(),
        };
        for (_, path) in &versions {
            if count == LARGEST {
                break 'pages;
            }
            count += 1;
            xml.push_str(&format!("  <url><loc>{}{}</loc>{lastmod}", escape(&base), escape(path)));
            for (locale, alternate) in &page.languages {
                xml.push_str(&format!(
                    "<xhtml:link rel=\"alternate\" hreflang=\"{}\" href=\"{}{}\"/>",
                    escape(locale),
                    escape(&base),
                    escape(alternate),
                ));
            }
            xml.push_str("</url>\n");
        }
    }

    xml.push_str("</urlset>\n");
    Ok(xml)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
