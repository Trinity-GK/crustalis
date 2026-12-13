//! `/sitemap.xml` and `/robots.txt` for the public site, built from published pages. A page with
//! translations lists every language version, each pointing at the others with `hreflang`.

use laravel::prelude::*;

use cms_kernel::support::content_cache;
use cms_module_pages::models::{LocalizedPage, Page as CmsPage, PageTranslation, Tag};
use cms_module_pages::support::content_types;

pub async fn sitemap() -> laravel::Result<Response> {
    let xml = content_cache::remember("sitemap", build_sitemap).await?;

    Ok(xml
        .into_response()
        .with_header("content-type", "application/xml; charset=utf-8")
        .with_header("cache-control", "public, max-age=3600"))
}

async fn build_sitemap() -> laravel::Result<String> {
    let base = base_url();
    let pages: Vec<CmsPage> = CmsPage::live()
        .filter(CmsPage::noindex.eq(false))
        .order_by(CmsPage::id)
        .limit(10_000)
        .get()
        .await?;
    let ids: Vec<u64> = pages.iter().map(|page| page.id).collect();
    let translations = PageTranslation::query()
        .filter(PageTranslation::page_id.is_in(ids))
        .get()
        .await?;

    let mut xml = String::from(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    xml.push_str(
        "\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n",
    );
    xml.push_str(&format!("  <url><loc>{}/</loc></url>\n", escape(&base)));

    for page in pages {
        let lastmod = page.updated_at.strftime("%Y-%m-%d").to_string();
        let versions: Vec<LocalizedPage> = std::iter::once(LocalizedPage::original(page.clone()))
            .chain(
                translations
                    .iter()
                    .filter(|translation| translation.page_id == page.id)
                    .map(|translation| LocalizedPage::translated(page.clone(), translation)),
            )
            .collect();

        for version in &versions {
            xml.push_str(&format!(
                "  <url><loc>{}{}</loc><lastmod>{lastmod}</lastmod>",
                escape(&base),
                escape(&version.url)
            ));

            if versions.len() > 1 {
                for alternate in &versions {
                    xml.push_str(&format!(
                        "<xhtml:link rel=\"alternate\" hreflang=\"{}\" href=\"{}{}\"/>",
                        escape(&alternate.locale),
                        escape(&base),
                        escape(&alternate.url),
                    ));
                }
            }

            xml.push_str("</url>\n");
        }
    }

    // Each type with live items has a list page of its own, like `/blog`.
    for kind in content_types::all()
        .into_iter()
        .filter(|kind| kind.key != content_types::PAGE.key)
    {
        if CmsPage::live()
            .filter(CmsPage::content_type.eq(kind.key))
            .exists()
            .await?
        {
            xml.push_str(&format!(
                "  <url><loc>{}/{}</loc></url>
",
                escape(&base),
                kind.prefix
            ));
        }
    }

    for tag in Tag::in_use().order_by(Tag::id).get().await? {
        xml.push_str(&format!(
            "  <url><loc>{}{}</loc></url>\n",
            escape(&base),
            escape(&tag.link().url)
        ));
    }

    xml.push_str("</urlset>\n");

    Ok(xml)
}

pub async fn robots() -> Response {
    let body = format!(
        "User-agent: *\nDisallow: /dashboard\nDisallow: /settings\nDisallow: /impersonate\nDisallow: /api\n\nSitemap: {}/sitemap.xml\n",
        base_url()
    );

    body.into_response()
        .with_header("content-type", "text/plain; charset=utf-8")
        .with_header("cache-control", "public, max-age=86400")
}

fn base_url() -> String {
    laravel::config().app.url.to_string().trim_end_matches('/').to_owned()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
