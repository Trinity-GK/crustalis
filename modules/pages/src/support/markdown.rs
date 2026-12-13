//! Page bodies are written in Markdown and rendered to HTML on the server. Authors are trusted to
//! write content, not code: whatever the Markdown produces (including raw HTML an author pastes in)
//! passes through an allowlist sanitizer before it reaches a browser.

use std::collections::HashSet;

use ammonia::{Builder, UrlRelative};
use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd, html};

use crate::support::blocks;

pub fn to_safe_html(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);

    let mut unsafe_html = String::with_capacity(markdown.len() * 3 / 2);
    html::push_html(&mut unsafe_html, with_blocks(Parser::new_ext(markdown, options)));

    sanitizer().clean(&unsafe_html).to_string()
}

/// HTML from elsewhere, such as a plugin's page section, cleaned with the page body's allowlist.
pub fn clean(html: &str) -> String {
    sanitizer().clean(html).to_string()
}

/// Turns ```` ```hero ````, ```` ```cta ```` and ```` ```gallery ```` fences, and those of module
/// blocks, into their blocks (see `blocks`); other fences stay code samples.
fn with_blocks<'a>(events: impl Iterator<Item = Event<'a>>) -> impl Iterator<Item = Event<'a>> {
    let mut block: Option<(String, String)> = None;

    events.filter_map(move |event| match (&mut block, event) {
        (None, Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))) if blocks::is_block(info.trim()) => {
            block = Some((info.trim().to_owned(), String::new()));
            None
        }
        (Some((_, source)), Event::Text(text)) => {
            source.push_str(&text);
            None
        }
        (Some(_), Event::End(TagEnd::CodeBlock)) => {
            let (kind, source) = block.take()?;
            blocks::render(&kind, &source).map(|html| Event::Html(CowStr::from(html)))
        }
        (Some(_), _) => None,
        (None, event) => Some(event),
    })
}

fn sanitizer() -> Builder<'static> {
    let mut builder = Builder::default();

    builder
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .url_relative(UrlRelative::PassThrough)
        .link_rel(Some("noopener noreferrer nofollow"))
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        // A goal's name, which analytics and experiments count clicks by (resources/js/shared/goals.ts).
        .add_tag_attributes("a", ["data-goal"])
        .add_tags(["input"])
        .add_allowed_classes("div", blocks::CLASSES[0].1.iter().copied())
        .add_allowed_classes("h2", blocks::CLASSES[1].1.iter().copied())
        .add_allowed_classes("p", blocks::CLASSES[2].1.iter().copied())
        .add_allowed_classes("a", blocks::CLASSES[3].1.iter().copied())
        .add_allowed_classes("img", blocks::CLASSES[4].1.iter().copied())
        .add_allowed_classes("figure", blocks::CLASSES[5].1.iter().copied())
        // Inputs are only there for task-list checkboxes: no text or password fields on pages.
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            ("input", "type") if value != "checkbox" => Some("checkbox".into()),
            _ => Some(value.into()),
        });
    for (element, classes) in crate::hooks::block_classes() {
        builder.add_allowed_classes(*element, classes.iter().copied());
    }
    builder.add_generic_attribute_prefixes(crate::hooks::block_attribute_prefixes().iter().copied());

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
    fn page_6_keeps_a_goal_name_on_links() {
        let html = to_safe_html("<a href=\"/book\" data-goal=\"booked\">Book</a> <span data-goal=\"x\">s</span>");

        assert!(html.contains(r#"data-goal="booked""#), "{html}");
        assert!(!html.contains(r#"<span data-goal"#), "{html}");
    }

    #[test]
    fn block_1_fences_become_blocks_with_escaped_values() {
        let html = to_safe_html(
            "```hero\ntitle: Hello <b>there</b>\ntext: Welcome\nimage: /storage/media/x/large.png\nbutton: Contact us | /contact\n```\n\n```cta\ntitle: Ready?\nbutton: Go | javascript:alert(1)\n```\n\n```gallery\n/a.png | First\n/b.png\n```\n\n```rust\nlet hero = 1;\n```",
        );

        assert!(html.contains(r#"<div class="not-prose cms-block cms-hero">"#), "{html}");
        assert!(html.contains("Hello &lt;b&gt;there&lt;/b&gt;"), "{html}");
        assert!(
            html.contains(r#"<a class="cms-button" href="/contact" rel="noopener noreferrer nofollow">Contact us</a>"#),
            "{html}"
        );
        assert!(!html.contains("javascript:"), "{html}");
        assert!(html.contains(r#"<figcaption>First</figcaption>"#), "{html}");
        assert!(
            html.contains("<pre><code>let hero = 1;"),
            "ordinary fences stay code: {html}"
        );
    }

    #[test]
    fn block_1_authors_cannot_use_other_classes() {
        let html = to_safe_html(r#"<div class="cms-hero fixed inset-0">x</div> <p class="hidden">y</p>"#);

        assert!(html.contains(r#"<div class="cms-hero">"#), "{html}");
        assert!(!html.contains("inset-0") && !html.contains("hidden"), "{html}");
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
