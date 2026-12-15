//! What the member form can fill in (SUBMIT-2), and what members' entries are checked for beyond
//! the editor's own checks (SUBMIT-3): Markdown without HTML or staff blocks, and pictures that are
//! the member's own.

use std::collections::HashSet;

use laravel::validation::InvalidInput;
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use serde_json::{Map, Value};

use cms_kernel::support::i18n;
use cms_module_media::models::Media;
use cms_module_pages::support::blocks;
use cms_module_pages::support::content_types::{ContentType, FieldKind, ids};

/// Whether the member form has an input for fields of `kind`.
pub fn handled(kind: &FieldKind) -> bool {
    matches!(
        kind,
        FieldKind::Text { .. }
            | FieldKind::LongText { .. }
            | FieldKind::Markdown { .. }
            | FieldKind::Number { .. }
            | FieldKind::Toggle
            | FieldKind::Date
            | FieldKind::DateTime
            | FieldKind::Choice { .. }
            | FieldKind::Link
            | FieldKind::Colour
            | FieldKind::Phone
            | FieldKind::Media { .. }
    )
}

/// The labels of `kind`'s fields the member form can't fill in: with any, it can't be opened.
pub fn unhandled(kind: &ContentType) -> Vec<&'static str> {
    kind.fields
        .iter()
        .filter(|field| !handled(&field.kind))
        .map(|field| field.label)
        .collect()
}

/// The addresses a member's own pictures are shown at, which their Markdown may show.
pub fn picture_urls(pictures: &[Media]) -> HashSet<String> {
    pictures
        .iter()
        .flat_map(|picture| {
            let urls = picture.urls();
            [urls.original, urls.large, urls.thumb]
        })
        .collect()
}

/// Adds to `errors` what's wrong with a member's Markdown under `name` ([`markdown_problems`]).
pub fn check_markdown(name: &str, text: &str, own: &HashSet<String>, errors: &mut InvalidInput) {
    for problem in markdown_problems(text, own) {
        errors.add(name, i18n::trans(problem));
    }
}

/// What's wrong with a member's Markdown, once per kind of problem: HTML (which the site would clean,
/// but a member has no use for), the site's blocks and heading attributes (staff's layout tools) and
/// pictures that aren't the member's own uploads (anything else could track who reads it).
pub fn markdown_problems(text: &str, own: &HashSet<String>) -> Vec<&'static str> {
    let mut problems: Vec<&'static str> = Vec::new();
    for event in Parser::new_ext(text, options()) {
        let problem = match event {
            Event::Html(_) | Event::InlineHtml(_) => "HTML isn't allowed here: use Markdown.",
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) if blocks::is_block(info.trim()) => {
                "Blocks such as ```hero aren't allowed here."
            }
            Event::Start(Tag::Image { dest_url, .. }) if !own.contains(dest_url.as_ref()) => {
                "Pictures must be ones you uploaded here."
            }
            // The site renders `## Title {#id .class}` with the id and classes staff's layouts use.
            Event::Start(Tag::Heading { id, classes, attrs, .. })
                if id.is_some() || !classes.is_empty() || !attrs.is_empty() =>
            {
                "Headings can't have {#id} or {.class} attributes here."
            }
            _ => continue,
        };
        if !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    problems
}

/// Whether `text` is one line of ordinary characters: no control characters (line breaks among
/// them), direction overrides or invisible ones that make text read differently than it is.
pub fn is_plain_line(text: &str) -> bool {
    !text.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                '\u{200B}'
                    | '\u{200E}'
                    | '\u{200F}'
                    | '\u{2028}'..='\u{202E}'
                    | '\u{2060}'..='\u{2064}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{061C}'
                    | '\u{FEFF}'
            )
    })
}

/// The words of a member's Markdown, without its markup or pictures, for staff to read at a glance.
pub fn plain_text(text: &str) -> String {
    let mut plain = String::new();
    let mut in_image = false;
    for event in Parser::new_ext(text, options()) {
        match event {
            Event::Start(Tag::Image { .. }) => in_image = true,
            Event::End(TagEnd::Image) => in_image = false,
            Event::Text(words) | Event::Code(words) if !in_image => plain.push_str(&words),
            Event::SoftBreak | Event::HardBreak => plain.push(' '),
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::CodeBlock) => {
                let kept = plain.trim_end().len();
                plain.truncate(kept);
                plain.push_str("\n\n");
            }
            _ => {}
        }
    }
    plain.trim().to_owned()
}

/// The options the site renders Markdown with (the pages module's `markdown::to_safe_html`), so
/// members' text is checked as it will be shown.
fn options() -> Options {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);
    options
}

/// Adds to `errors` the type's media fields that name files other than the member's own, and its
/// Markdown fields' problems ([`check_markdown`]).
pub fn check_values(
    kind: &ContentType,
    values: &Map<String, Value>,
    pictures: &[Media],
    own_urls: &HashSet<String>,
    errors: &mut InvalidInput,
) {
    for field in kind.fields {
        let Some(value) = values.get(field.key) else {
            continue;
        };
        let name = format!("fields.{}", field.key);
        match field.kind {
            FieldKind::Media { .. } => {
                let ids = ids(&string_ids(value));
                if ids.iter().any(|id| !pictures.iter().any(|picture| picture.id == *id)) {
                    errors.add(name, i18n::trans("Pictures must be ones you uploaded here."));
                }
            }
            FieldKind::Markdown { .. } => {
                if let Some(text) = value.as_str() {
                    check_markdown(&name, text, own_urls, errors);
                }
            }
            _ => {}
        }
    }
}

/// Ids sent as text (`"12"`) read as numbers, as the editor's own check reads them.
fn string_ids(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(string_ids).collect()),
        Value::String(text) => text.trim().parse::<u64>().map_or(Value::Null, Value::from),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems(text: &str, own: &[&str]) -> usize {
        let own = own.iter().map(|url| (*url).to_owned()).collect();
        markdown_problems(text, &own).len()
    }

    #[test]
    fn titles_are_one_line_of_ordinary_characters() {
        assert!(is_plain_line("Balcony herbs: basil & mint 🌿"));
        assert!(!is_plain_line("Herbs\nBcc: everyone"));
        assert!(!is_plain_line("evil\u{202E}gnp.exe"));
        assert!(!is_plain_line("Ada\u{200B}Admin"));
    }

    #[test]
    fn plain_text_keeps_the_words_only() {
        assert_eq!(
            plain_text(
                "## Herbs\n\nBasil, **mint** and [the guide](https://example.com).\n\n![a photo](/storage/x.jpg)\n\n- one\n- `two`"
            ),
            "Herbs\n\nBasil, mint and the guide.\n\none\n\ntwo"
        );
    }

    #[test]
    fn submit_3_markdown_takes_no_html_blocks_or_strange_pictures() {
        assert_eq!(
            problems("Some **bold** text and a [link](https://example.com).", &[]),
            0
        );
        assert_eq!(problems("```rust\nfn main() {}\n```", &[]), 0);
        assert_eq!(
            problems("![Mine](/storage/media/a/large.jpg)", &["/storage/media/a/large.jpg"]),
            0
        );

        assert_eq!(problems("<img src=x onerror=alert(1)>", &[]), 1);
        assert_eq!(problems("Hello <b>there</b>", &[]), 1);
        assert_eq!(problems("```hero\ntitle: Buy now\n```", &[]), 1);
        assert_eq!(problems("![Pixel](https://tracker.example/p.gif)", &[]), 1);
        assert_eq!(problems("## Buy now {.hero}", &[]), 1);
        assert_eq!(problems("## Contents {#top}", &[]), 1);
        assert_eq!(problems("## A plain heading", &[]), 0);
        assert_eq!(
            problems("![Theirs](/storage/media/b/large.jpg)", &["/storage/media/a/large.jpg"]),
            1
        );
        // One message per kind of problem, however often it's made.
        assert_eq!(problems("<b>a</b> <i>b</i>", &[]), 1);
    }
}
