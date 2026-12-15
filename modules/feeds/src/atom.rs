//! Writes an Atom feed. Each entry carries the page's sanitized HTML, with links made absolute.

use cms_module_pages::models::LocalizedPage;
use cms_module_pages::support::markdown;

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

/// The current site's address (`SITE_URL`, another site's host): `APP_URL` is the admin's on a
/// separate admin service.
fn base_url() -> String {
    cms_kernel::support::seo::site_base()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
