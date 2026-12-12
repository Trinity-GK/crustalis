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

use serde::Serialize;
use ts_rs::TS;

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

/// How the visual editor shows a block: its name in the menu, an icon, and the form that writes its
/// fence. A block with `fields` is a form of `key: value` lines; with `images`, a list of images
/// with captions (the gallery); with neither, the fence's text as it is. Modules describe theirs
/// with [`Module::block_types`](crate::modules::Module::block_types).
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct BlockType {
    pub kind: String,
    pub label: String,
    pub icon: String,
    pub fields: Vec<BlockField>,
    pub images: bool,
    /// The fence's text a new block starts with, when it has no fields.
    pub example: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct BlockField {
    pub key: String,
    pub label: String,
    pub input: BlockInput,
    pub help: Option<String>,
}

/// How a field is entered. Every value is one line: `long` is a text area whose line breaks become
/// spaces, and `button` is a label and an address written as `Label | /address`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum BlockInput {
    Text,
    Long,
    Url,
    Image,
    Button,
}

impl BlockType {
    pub fn new(kind: &str, label: &str) -> Self {
        Self {
            kind: kind.to_owned(),
            label: label.to_owned(),
            icon: "i-lucide-square-dashed".to_owned(),
            fields: Vec::new(),
            images: false,
            example: String::new(),
        }
    }

    /// A Lucide icon for the menu, such as `i-lucide-quote`.
    pub fn icon(mut self, icon: &str) -> Self {
        icon.clone_into(&mut self.icon);
        self
    }

    pub fn field(mut self, key: &str, label: &str, input: BlockInput) -> Self {
        self.fields.push(BlockField {
            key: key.to_owned(),
            label: label.to_owned(),
            input,
            help: None,
        });
        self
    }

    /// Help under the last field added.
    pub fn help(mut self, help: &str) -> Self {
        if let Some(field) = self.fields.last_mut() {
            field.help = Some(help.to_owned());
        }
        self
    }

    pub fn images(mut self) -> Self {
        self.images = true;
        self
    }

    pub fn example(mut self, example: &str) -> Self {
        example.clone_into(&mut self.example);
        self
    }

    /// A form guessed from an example's `key: value` lines, one text field per key, for blocks that
    /// describe nothing more (a plugin's). Without such lines the block is edited as text.
    pub fn from_example(kind: &str, label: &str, example: &str) -> Self {
        let mut block = Self::new(kind, label).example(example);
        let keys = example
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(key, _)| key.trim())
            .filter(|key| !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
        for key in keys {
            let mut label = key.replace(['_', '-'], " ");
            if let Some(first) = label.get(..1) {
                label.replace_range(..1, &first.to_uppercase());
            }
            block = block.field(key, &label, BlockInput::Text);
        }
        block
    }
}

/// Every block the visual editor offers on this site: the core's, then each installed module's
/// (as it describes them, or as text when it doesn't), then those known while running (plugins').
pub fn types() -> Vec<BlockType> {
    let mut types = vec![
        BlockType::new("hero", "Hero")
            .icon("i-lucide-panel-top")
            .field("title", "Title", BlockInput::Text)
            .field("text", "Text", BlockInput::Long)
            .field("image", "Image", BlockInput::Image)
            .field("alt", "Image description", BlockInput::Text)
            .help("For people who can't see the image. Leave it empty if it's only decoration.")
            .field("button", "Button", BlockInput::Button),
        BlockType::new("cta", "Call to action")
            .icon("i-lucide-megaphone")
            .field("title", "Title", BlockInput::Text)
            .field("text", "Text", BlockInput::Long)
            .field("button", "Button", BlockInput::Button),
        BlockType::new("gallery", "Gallery").icon("i-lucide-images").images(),
    ];
    for module in crate::modules::installed() {
        types.extend(module.block_types());
    }
    for kind in crate::modules::block_kinds() {
        if !types.iter().any(|block| block.kind == kind) {
            types.push(BlockType::new(kind, kind));
        }
    }
    for block in crate::modules::block_types_now() {
        if !types.iter().any(|other| other.kind == block.kind) {
            types.push(block);
        }
    }
    types
}

/// Whether a fence named `kind` is a block: a core one or one an installed module adds.
pub fn is_block(kind: &str) -> bool {
    KINDS.contains(&kind) || crate::modules::block(kind).is_some() || crate::modules::is_block_now(kind)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_without_a_form_gets_one_from_its_example() {
        let block = BlockType::from_example("price", "Price", "amount: 10\nper_month: yes\nnot a field\n");

        let keys: Vec<_> = block
            .fields
            .iter()
            .map(|field| (field.key.as_str(), field.label.as_str()))
            .collect();
        assert_eq!(keys, [("amount", "Amount"), ("per_month", "Per month")]);
        assert_eq!(block.example, "amount: 10\nper_month: yes\nnot a field\n");

        assert!(BlockType::from_example("raw", "Raw", "just text").fields.is_empty());
    }
}
