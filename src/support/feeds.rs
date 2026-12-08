//! Atom feeds of live pages (`/feed.xml`, `/tags/{slug}/feed.xml`), so readers can follow the site
//! in a feed reader. Each entry carries the page's sanitized HTML, with links made absolute.

use crate::models::LocalizedPage;
use crate::support::markdown;

pub const ENTRIES: u64 = 20;

/// `title` names the feed; `path` is where it's served, and `alternate` the HTML page it mirrors.
pub fn atom(title: &str, path: &str, alternate: &str, pages: &[LocalizedPage]) -> String {
    let base = base_url();
    let updated = pages
        .iter()
        .map(|page| page.page.updated_at)
        .max()
        .map(|at| at.to_string())
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_owned());

    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    xml.push_str(&format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"{base}/\">\n  <title>{}</title>\n  <id>{base}{path}</id>\n  <link rel=\"self\" type=\"application/atom+xml\" href=\"{base}{path}\"/>\n  <link rel=\"alternate\" type=\"text/html\" href=\"{base}{alternate}\"/>\n  <updated>{updated}</updated>\n",
        escape(title),
        base = escape(&base),
        path = escape(path),
        alternate = escape(alternate),
    ));

    for page in pages {
        let url = format!("{base}{}", page.url);
        let published = page.page.published_at.unwrap_or(page.page.created_at);
        xml.push_str(&format!(
            "  <entry>\n    <title>{}</title>\n    <id>{url}</id>\n    <link rel=\"alternate\" type=\"text/html\" href=\"{url}\"/>\n    <published>{published}</published>\n    <updated>{}</updated>\n",
            escape(&page.page.title),
            page.page.updated_at,
            url = escape(&url),
        ));
        if let Some(excerpt) = page
            .page
            .excerpt
            .as_deref()
            .filter(|excerpt| !excerpt.trim().is_empty())
        {
            xml.push_str(&format!("    <summary>{}</summary>\n", escape(excerpt)));
        }
        xml.push_str(&format!(
            "    <content type=\"html\">{}</content>\n  </entry>\n",
            escape(&markdown::to_safe_html(&page.page.body))
        ));
    }

    xml.push_str("</feed>\n");
    xml
}

fn base_url() -> String {
    laravel::config().app.url.to_string().trim_end_matches('/').to_owned()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
