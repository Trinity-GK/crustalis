//! Page bodies are written in Markdown and rendered to HTML on the server. Authors are trusted to
//! write content, not code: whatever the Markdown produces (including raw HTML an author pastes in)
//! passes through an allowlist sanitizer before it reaches a browser.

use std::collections::HashSet;

use ammonia::{Builder, UrlRelative};
use pulldown_cmark::{Options, Parser, html};

pub fn to_safe_html(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);

    let mut unsafe_html = String::with_capacity(markdown.len() * 3 / 2);
    html::push_html(&mut unsafe_html, Parser::new_ext(markdown, options));

    sanitizer().clean(&unsafe_html).to_string()
}

fn sanitizer() -> Builder<'static> {
    let mut builder = Builder::default();

    builder
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .url_relative(UrlRelative::PassThrough)
        .link_rel(Some("noopener noreferrer nofollow"))
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tags(["input"])
        // Inputs are only there for task-list checkboxes: no text or password fields on pages.
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            ("input", "type") if value != "checkbox" => Some("checkbox".into()),
            _ => Some(value.into()),
        });

    builder
}

#[cfg(test)]
mod tests {
    use super::to_safe_html;

    #[test]
    fn page_6_renders_markdown() {
        let html = to_safe_html("# Hello\n\nSome **bold** text and a [link](https://example.com).");

        assert!(html.contains("<h1>Hello</h1>"));
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains(r#"<a href="https://example.com" rel="noopener noreferrer nofollow">link</a>"#));
    }

    #[test]
    fn page_6_strips_scripts_handlers_and_dangerous_urls() {
        let html = to_safe_html(
            "<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n[click](javascript:alert(1))\n\n<iframe src=\"https://evil.example\"></iframe>\n\n<a href=\"#\" style=\"position:fixed\">x</a>",
        );

        for forbidden in ["<script", "onerror", "javascript:", "<iframe", "style="] {
            assert!(!html.contains(forbidden), "{forbidden} survived: {html}");
        }
    }

    #[test]
    fn page_6_inputs_are_only_task_list_checkboxes() {
        let html = to_safe_html(
            "- [x] done

<input type=\"password\" placeholder=\"Your password\">",
        );

        assert!(html.contains(r#"type="checkbox""#));
        assert!(!html.contains("password"), "{html}");
    }
}
