//! Page blocks: a hero, a call to action and an image gallery, written in Markdown as fenced blocks
//! so they work in the same editor, preview and sanitizer as the rest of a page:
//!
//! ````markdown
//! ```hero
//! title: Welcome
//! text: What this site is about.
//! image: /storage/media/banner/large.png
//! button: Get in touch | /contact
//! ```
//!
//! ```gallery
//! /storage/media/one/large.png | A caption
//! /storage/media/two/large.png
//! ```
//! ````
//!
//! `cta` takes `title`, `text` and `button`. Every value is escaped here, and the HTML still passes
//! through the sanitizer afterwards, which only lets these blocks' own classes through.
//!
//! Modules add their own kinds with [`Module::blocks`](crate::modules::Module::blocks): the same
//! fence syntax, rendered by the module, and sanitized like everything else.

pub const KINDS: [&str; 3] = ["hero", "cta", "gallery"];

/// The classes block HTML may carry, per element, for the sanitizer's allowlist.
pub const CLASSES: [(&str, &[&str]); 6] = [
    (
        "div",
        &[
            "not-prose",
            "cms-block",
            "cms-hero",
            "cms-cta",
            "cms-gallery",
            "cms-block-body",
        ],
    ),
    ("h2", &["cms-block-title"]),
    ("p", &["cms-block-text"]),
    ("a", &["cms-button"]),
    ("img", &["cms-block-image"]),
    ("figure", &["cms-gallery-item"]),
];

/// A block a module adds: written as a fence named `kind`, rendered by `render` from the fence's
/// text. The HTML still goes through the page sanitizer, so scripts, handlers, styles and unknown
/// classes are dropped; `classes` lists the ones it may keep, per element, each starting with the
/// module's name and a dash (`examples-reviews`).
#[derive(Debug, Clone, Copy)]
pub struct Block {
    pub kind: &'static str,
    pub render: fn(&str) -> String,
    pub classes: &'static [(&'static str, &'static [&'static str])],
}

/// Whether a fence named `kind` is a block: a core one or one an installed module adds.
pub fn is_block(kind: &str) -> bool {
    KINDS.contains(&kind) || crate::modules::block(kind).is_some() || crate::modules::block_now(kind, "").is_some()
}

/// The block's HTML, or `None` for a fence that isn't a block (an ordinary code sample).
pub fn render(kind: &str, source: &str) -> Option<String> {
    match kind {
        "hero" => Some(hero(&Fields::parse(source))),
        "cta" => Some(call_to_action(&Fields::parse(source))),
        "gallery" => Some(gallery(source)),
        _ => match crate::modules::block(kind) {
            Some(block) => Some((block.render)(source)),
            None => crate::modules::block_now(kind, source),
        },
    }
}

/// `key: value` lines, as the hero and call to action take them; for module blocks too.
pub struct Fields<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Fields<'a> {
    pub fn parse(source: &'a str) -> Self {
        Self(
            source
                .lines()
                .filter_map(|line| line.split_once(':'))
                .map(|(key, value)| (key.trim(), value.trim()))
                .filter(|(_, value)| !value.is_empty())
                .collect(),
        )
    }

    pub fn get(&self, key: &str) -> Option<&'a str> {
        self.0
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| *value)
    }
}

fn hero(fields: &Fields) -> String {
    let image = fields
        .get("image")
        .map(|src| {
            format!(
                r#"<img class="cms-block-image" src="{}" alt="{}">"#,
                escape(src),
                escape(fields.get("alt").unwrap_or(""))
            )
        })
        .unwrap_or_default();

    format!(
        r#"<div class="not-prose cms-block cms-hero">{image}<div class="cms-block-body">{}</div></div>"#,
        body(fields)
    )
}

fn call_to_action(fields: &Fields) -> String {
    format!(
        r#"<div class="not-prose cms-block cms-cta"><div class="cms-block-body">{}</div></div>"#,
        body(fields)
    )
}

fn body(fields: &Fields) -> String {
    let mut html = String::new();

    if let Some(title) = fields.get("title") {
        html.push_str(&format!(r#"<h2 class="cms-block-title">{}</h2>"#, escape(title)));
    }
    if let Some(text) = fields.get("text") {
        html.push_str(&format!(r#"<p class="cms-block-text">{}</p>"#, escape(text)));
    }
    if let Some((label, href)) = fields.get("button").and_then(|button| button.split_once('|')) {
        html.push_str(&format!(
            r#"<p class="cms-block-text"><a class="cms-button" href="{}">{}</a></p>"#,
            escape(href.trim()),
            escape(label.trim())
        ));
    }

    html
}

fn gallery(source: &str) -> String {
    let items: String = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (src, caption) = line.split_once('|').unwrap_or((line, ""));
            let caption = caption.trim();
            let figcaption = match caption.is_empty() {
                true => String::new(),
                false => format!("<figcaption>{}</figcaption>", escape(caption)),
            };
            format!(
                r#"<figure class="cms-gallery-item"><img src="{}" alt="{}">{figcaption}</figure>"#,
                escape(src.trim()),
                escape(caption)
            )
        })
        .collect();

    format!(r#"<div class="not-prose cms-block cms-gallery">{items}</div>"#)
}

/// Escapes text for HTML content and attribute values.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
