//! WordPress post HTML to this CMS's Markdown. The HTML is cleaned first with an allow-list
//! (no scripts, styles, forms, event handlers or `javascript:` links), then converted. Pages
//! render Markdown through the same sanitiser as any page, which allows no iframes, so YouTube and
//! Vimeo embeds become plain links and other iframes are dropped.

use std::collections::HashSet;

use ammonia::{Builder, UrlRelative};

/// WordPress shortcodes whose tags are dropped (their content stays).
const SHORTCODES: [&str; 7] = [
    "caption",
    "gallery",
    "embed",
    "video",
    "audio",
    "playlist",
    "wp_caption",
];

/// Markdown for `html`, and the image addresses it uses (to download and replace).
pub fn to_markdown(html: &str) -> (String, Vec<String>) {
    let html = embeds_to_links(&strip_shortcodes(html));
    let html = paragraphs(&html);
    let clean = sanitizer().clean(&html).to_string();
    let images = image_sources(&clean);

    let markdown = htmd::HtmlToMarkdown::builder()
        .skip_tags(vec!["script", "style"])
        .build()
        .convert(&clean)
        .unwrap_or_default();

    (markdown.trim().to_owned(), images)
}

fn sanitizer() -> Builder<'static> {
    let mut builder = Builder::empty();
    builder
        .add_tags([
            "p",
            "br",
            "a",
            "img",
            "h1",
            "h2",
            "h3",
            "h4",
            "h5",
            "h6",
            "ul",
            "ol",
            "li",
            "blockquote",
            "pre",
            "code",
            "em",
            "strong",
            "b",
            "i",
            "del",
            "s",
            "table",
            "thead",
            "tbody",
            "tr",
            "th",
            "td",
            "figure",
            "figcaption",
            "hr",
        ])
        .add_tag_attributes("a", ["href", "title"])
        .add_tag_attributes("img", ["src", "alt", "title"])
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .url_relative(UrlRelative::PassThrough)
        .link_rel(None)
        .clean_content_tags(HashSet::from([
            "script", "style", "noscript", "template", "iframe", "object",
        ]));
    builder
}

/// `[caption id="x"]…[/caption]` → `…`. Only the known WordPress shortcodes, so ordinary text in
/// square brackets stays.
fn strip_shortcodes(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let name: String = after
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        match after.find(']') {
            Some(end) if SHORTCODES.contains(&name.as_str()) => rest = &after[end + 1..],
            _ => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// YouTube and Vimeo iframes become links on their own line; other iframes are left for the
/// sanitiser to drop.
fn embeds_to_links(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<iframe") {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let end = tail
            .find("</iframe>")
            .map(|end| end + "</iframe>".len())
            .unwrap_or(tail.len());
        let tag = &tail[..end];
        if let Some(src) = attribute_value(tag, "src").filter(|src| is_video(src)) {
            out.push_str(&format!("<p><a href=\"{src}\">{src}</a></p>"));
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

fn is_video(src: &str) -> bool {
    url::Url::parse(src).ok().is_some_and(|url| {
        url.scheme() == "https"
            && matches!(
                url.host_str(),
                Some("www.youtube.com" | "youtube.com" | "www.youtube-nocookie.com" | "player.vimeo.com")
            )
    })
}

/// WordPress stores posts with blank lines for paragraphs (it adds `<p>` when showing them), so
/// text without block tags is split into paragraphs here.
fn paragraphs(html: &str) -> String {
    let has_blocks = [
        "<p",
        "<div",
        "<h1",
        "<h2",
        "<h3",
        "<ul",
        "<ol",
        "<table",
        "<blockquote",
        "<figure",
        "<pre",
    ]
    .iter()
    .any(|tag| html.contains(tag));
    if has_blocks {
        return html.to_owned();
    }
    html.replace("\r\n", "\n")
        .split("\n\n")
        .map(str::trim)
        .filter(|paragraph| !paragraph.is_empty())
        .map(|paragraph| format!("<p>{}</p>", paragraph.replace('\n', "<br>")))
        .collect()
}

/// Every `<img src>` in cleaned HTML, once each.
fn image_sources(html: &str) -> Vec<String> {
    let mut sources = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find("<img") {
        let tail = &rest[start..];
        let end = tail.find('>').unwrap_or(tail.len());
        if let Some(src) = attribute_value(&tail[..end], "src") {
            let src = src.replace("&amp;", "&");
            if !sources.contains(&src) {
                sources.push(src);
            }
        }
        rest = &tail[end..];
    }
    sources
}

fn attribute_value(tag: &str, name: &str) -> Option<String> {
    let start = tag.find(&format!("{name}=\""))? + name.len() + 2;
    let end = tag[start..].find('"')?;
    Some(tag[start..start + end].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_2_html_becomes_markdown_without_anything_dangerous() {
        let (markdown, images) = to_markdown(
            "<h2>Title</h2><p>Some <strong>bold</strong> and <a href=\"https://example.com\" onclick=\"x()\">a link</a>.</p>\
             <script>alert(1)</script><p><a href=\"javascript:alert(1)\">bad</a></p>\
             [caption id=\"a\"]<img src=\"https://old.example.com/wp-content/uploads/cat.jpg\" alt=\"Cat\">[/caption]\
             <iframe src=\"https://evil.example/\"></iframe>\
             <iframe src=\"https://www.youtube.com/embed/abc\"></iframe>",
        );

        assert!(markdown.contains("## Title"), "{markdown}");
        assert!(markdown.contains("**bold**"), "{markdown}");
        assert!(markdown.contains("[a link](https://example.com)"), "{markdown}");
        assert!(markdown.contains("https://www.youtube.com/embed/abc"), "{markdown}");
        for forbidden in ["alert", "javascript:", "onclick", "evil.example", "caption", "<iframe"] {
            assert!(!markdown.contains(forbidden), "{forbidden} survived: {markdown}");
        }
        assert_eq!(images, ["https://old.example.com/wp-content/uploads/cat.jpg"]);
    }

    #[test]
    fn import_2_blank_lines_become_paragraphs() {
        let (markdown, _) = to_markdown("First line\n\nSecond [not a shortcode] line");

        assert_eq!(markdown, "First line\n\nSecond \\[not a shortcode\\] line");
    }
}
