//! The `qr` block: a code for any link, with an optional caption. A link on the site (`/pages/…`)
//! is made absolute, since a phone scanning the code has no page to be relative to.
//!
//! ````markdown
//! ```qr
//! link: /pages/menu
//! caption: Scan for today's menu
//! ```
//! ````

use cms_kernel::modules::escape;
use cms_module_pages::hooks::{Block, BlockInput, BlockType, Fields};

pub const BLOCKS: &[Block] = &[Block {
    kind: "qr",
    render,
    classes: &[("figure", &["qr_codes-code"]), ("img", &["qr_codes-image"])],
}];

fn render(source: &str) -> String {
    let fields = Fields::parse(source);
    let Some(link) = link(fields.get("link").unwrap_or_default(), &crate::codes::base()) else {
        return String::new();
    };
    let Some(src) = crate::images::src(&link) else {
        return String::new();
    };

    figure(&link, &src, fields.get("caption").unwrap_or_default())
}

fn figure(link: &str, src: &str, caption: &str) -> String {
    let caption = match caption.trim() {
        "" => String::new(),
        caption => format!("<figcaption>{}</figcaption>", escape(caption)),
    };

    format!(
        r#"<figure class="qr_codes-code"><a href="{}"><img class="qr_codes-image" src="{}" alt="QR code: {}" width="160" height="160"></a>{caption}</figure>"#,
        escape(link),
        escape(src),
        escape(link)
    )
}

/// The link the code holds: `http(s)://…` as written, or a path on the site made absolute.
fn link(written: &str, base: &str) -> Option<String> {
    let written = written.trim();
    let lower = written.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Some(written.to_owned());
    }
    if written.starts_with('/') && !written.starts_with("//") {
        return Some(format!("{base}{written}"));
    }
    None
}

pub fn block_types() -> Vec<BlockType> {
    vec![
        BlockType::new("qr", "QR code")
            .icon("i-lucide-qr-code")
            .field("link", "Link", BlockInput::Url)
            .help("A page on this site, such as /pages/menu, or a full https:// address.")
            .field("caption", "Caption", BlockInput::Text),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_web_addresses_or_paths_on_the_site() {
        let base = "https://example.com";
        assert_eq!(
            link(" /pages/menu ", base).as_deref(),
            Some("https://example.com/pages/menu")
        );
        assert_eq!(
            link("https://other.example/x", base).as_deref(),
            Some("https://other.example/x")
        );
        assert_eq!(link("//evil.example", base), None);
        assert_eq!(link("javascript:alert(1)", base), None);
        assert_eq!(link("", base), None);
    }

    #[test]
    fn the_figure_escapes_the_link_and_caption() {
        let html = figure("https://example.com/?a=1&b=\"2\"", "/qr.svg?to=x&k=y", "<b>Scan</b>");
        assert!(
            html.contains("href=\"https://example.com/?a=1&amp;b=&quot;2&quot;\""),
            "{html}"
        );
        assert!(
            html.contains("<figcaption>&lt;b&gt;Scan&lt;/b&gt;</figcaption>"),
            "{html}"
        );
        assert!(!figure("https://example.com", "/qr.svg", " ").contains("figcaption"));
    }
}
