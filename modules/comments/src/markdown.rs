//! The Markdown commenters may write: paragraphs, emphasis, code, quotes, lists and links. Raw
//! HTML shows as text, anything else (headings, images, tables) is reduced to its text, and links
//! get `rel="nofollow ugc"` so they pass no search ranking.

use std::collections::HashSet;
use std::sync::LazyLock;

use pulldown_cmark::{Event, Options, Parser, html};

static CLEANER: LazyLock<ammonia::Builder<'static>> = LazyLock::new(|| {
    let mut builder = ammonia::Builder::default();
    builder
        .tags(HashSet::from([
            "p",
            "br",
            "em",
            "strong",
            "code",
            "pre",
            "a",
            "ul",
            "ol",
            "li",
            "blockquote",
        ]))
        .generic_attributes(HashSet::new())
        .tag_attributes(std::collections::HashMap::from([("a", HashSet::from(["href"]))]))
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .link_rel(Some("nofollow ugc noopener noreferrer"));
    builder
});

pub fn render(source: &str) -> String {
    let events = Parser::new_ext(source, Options::empty()).map(|event| match event {
        Event::Html(text) | Event::InlineHtml(text) => Event::Text(text),
        event => event,
    });
    let mut unsafe_html = String::new();
    html::push_html(&mut unsafe_html, events);

    CLEANER.clean(&unsafe_html).to_string()
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn comments_markdown_is_a_safe_subset() {
        let html = render(
            "# Hi\n\n*yes* [site](https://example.com) <script>alert(1)</script> ![x](https://e.com/x.png) [bad](javascript:alert(1))",
        );
        assert!(html.contains("<em>yes</em>"));
        assert!(html.contains(r#"<a href="https://example.com" rel="nofollow ugc noopener noreferrer">site</a>"#));
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<h1") && !html.contains("<img") && !html.contains("javascript:"));
    }
}
