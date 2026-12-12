//! Open Graph images, like nuxt-og-image: a 1200×630 PNG card for every page (its title, the site's
//! name and the page's excerpt) and one for the site, drawn from an SVG template with resvg. Link
//! previews in chat apps and social networks show it.
//!
//! Text is set in the machine's fonts: Inter where installed, with Japanese and other scripts
//! falling back to whatever covers them (the Docker image installs Inter and IPA Gothic). All text
//! is XML-escaped into the template, which has no links or images, so a title can't inject markup.

use std::sync::OnceLock;

use resvg::{tiny_skia, usvg};

pub const WIDTH: u32 = 1200;
pub const HEIGHT: u32 = 630;

const FONTS: &str = "Inter, 'Inter Variable', 'Segoe UI', 'Helvetica Neue', Arial, 'IPAGothic', 'Noto Sans CJK JP', 'Yu Gothic', 'Hiragino Sans', 'DejaVu Sans', sans-serif";

pub struct Card<'a> {
    pub title: &'a str,
    pub site_name: &'a str,
    pub detail: Option<&'a str>,
}

/// The card as PNG bytes. CPU work; call it from a blocking thread.
pub fn render(card: &Card<'_>) -> Result<Vec<u8>, String> {
    let options = usvg::Options {
        font_family: "sans-serif".to_owned(),
        ..usvg::Options::default()
    };

    let tree = usvg::Tree::from_str(&svg(card), &options, &resolvers()).map_err(|error| error.to_string())?;
    let mut pixmap = tiny_skia::Pixmap::new(WIDTH, HEIGHT).ok_or("pixmap")?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());

    pixmap.encode_png().map_err(|error| error.to_string())
}

/// The system fonts, loaded once, with Inter as the sans-serif family.
fn resolvers() -> usvg::Resolvers<'static> {
    static FONTS: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    let font = FONTS.get_or_init(|| {
        usvg::FontdbResolver::new(|| {
            let mut database = usvg::fontdb::Database::new();
            database.load_system_fonts();
            database.set_sans_serif_family("Inter");
            database
        })
    });
    usvg::Resolvers {
        font,
        ..usvg::Resolvers::default()
    }
}

fn svg(card: &Card<'_>) -> String {
    let title_lines = wrap(card.title, 30.0, 3);
    let title_size = if title_lines.len() > 2 { 60 } else { 68 };
    let line_height = f64::from(title_size) * 1.15;
    let title_top = 250.0 - (title_lines.len() as f64 - 1.0) * line_height / 2.0;

    let title = title_lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            format!(
                r#"<tspan x="80" y="{:.0}">{}</tspan>"#,
                title_top + index as f64 * line_height,
                escape(line)
            )
        })
        .collect::<String>();

    let detail = card
        .detail
        .map(|detail| wrap(detail, 62.0, 2))
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(index, line)| format!(r#"<tspan x="80" y="{}">{}</tspan>"#, 470 + index * 40, escape(line)))
        .collect::<String>();

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}">
<defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#0f172a"/><stop offset="1" stop-color="#312e81"/></linearGradient></defs>
<rect width="{WIDTH}" height="{HEIGHT}" fill="url(#bg)"/>
<rect x="80" y="80" width="64" height="8" rx="4" fill="#818cf8"/>
<text font-family="{FONTS}" fill="#c7d2fe" font-size="30" font-weight="600"><tspan x="80" y="140">{site}</tspan></text>
<text font-family="{FONTS}" fill="#ffffff" font-size="{title_size}" font-weight="700">{title}</text>
<text font-family="{FONTS}" fill="#cbd5e1" font-size="30">{detail}</text>
</svg>"##,
        site = escape(&truncate(card.site_name, 60.0)),
    )
}

/// The installed-app icon: the site name's first letter on the card's colours, full-bleed so it
/// works as a maskable icon too (the letter stays inside the safe centre circle). PNG bytes.
pub fn app_icon(site_name: &str, size: u32) -> Result<Vec<u8>, String> {
    let options = usvg::Options {
        font_family: "sans-serif".to_owned(),
        ..usvg::Options::default()
    };

    let letter = site_name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default();
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 100 100">
<defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#0f172a"/><stop offset="1" stop-color="#312e81"/></linearGradient></defs>
<rect width="100" height="100" fill="url(#bg)"/>
<text x="50" y="50" dy="0.35em" text-anchor="middle" font-family="{FONTS}" font-size="46" font-weight="700" fill="#ffffff">{letter}</text>
</svg>"##,
        letter = escape(&letter),
    );

    let tree = usvg::Tree::from_str(&svg, &options, &resolvers()).map_err(|error| error.to_string())?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size).ok_or("pixmap")?;
    let scale = size as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    pixmap.encode_png().map_err(|error| error.to_string())
}

/// How wide `c` is in "average Latin letters": CJK and other wide characters count double.
fn width_of(c: char) -> f64 {
    match c as u32 {
        0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 => {
            1.9
        }
        _ if c.is_uppercase() => 1.15,
        _ => 1.0,
    }
}

/// Breaks `text` into at most `max_lines` lines about `columns` letters wide, at spaces where there
/// are any (and anywhere in scripts without them), ending the last with "…" if it doesn't fit.
fn wrap(text: &str, columns: f64, max_lines: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut width = 0.0;

    for word in text.split_inclusive(' ') {
        let word_width: f64 = word.chars().map(width_of).sum();

        if width + word_width > columns && !line.is_empty() && word_width <= columns {
            lines.push(line.trim_end().to_owned());
            line = String::new();
            width = 0.0;
        }

        for c in word.chars() {
            if width + width_of(c) > columns && !line.is_empty() {
                lines.push(line.trim_end().to_owned());
                line = String::new();
                width = 0.0;
            }
            if line.is_empty() && c == ' ' {
                continue;
            }
            line.push(c);
            width += width_of(c);
        }
    }
    if !line.trim().is_empty() {
        lines.push(line.trim_end().to_owned());
    }

    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            *last = truncate(&format!("{last}…"), columns);
            if !last.ends_with('…') {
                last.push('…');
            }
        }
    }

    lines
}

fn truncate(text: &str, columns: f64) -> String {
    let mut width = 0.0;
    let mut kept = String::new();
    for c in text.trim().chars() {
        width += width_of(c);
        if width > columns {
            kept = kept.trim_end().to_owned();
            kept.push('…');
            return kept;
        }
        kept.push(c);
    }
    kept
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            '\'' => "&apos;".to_owned(),
            c => c.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn og_1_long_titles_wrap_and_end_with_an_ellipsis() {
        let lines = wrap(
            "A very long page title that goes on and on well past what fits on three lines of the card",
            30.0,
            3,
        );

        assert_eq!(lines.len(), 3);
        assert!(
            lines.iter().all(|line| line.chars().map(width_of).sum::<f64>() <= 31.0),
            "{lines:?}"
        );
        assert!(lines[2].ends_with('…'));
        assert_eq!(
            wrap("会社概要と私たちのミッションについて詳しくご紹介します", 30.0, 3).len(),
            2
        );
    }

    #[test]
    fn og_1_text_cannot_inject_markup() {
        let svg = svg(&Card {
            title: r#"</text><image href="file:///etc/passwd"/><text>"#,
            site_name: "A & B",
            detail: None,
        });

        assert!(!svg.contains("<image"));
        assert!(svg.contains("&lt;/text&gt;&lt;image"));
        assert!(svg.contains("A &amp; B"));
    }

    #[test]
    fn og_1_renders_a_png_card() {
        let png = render(&Card {
            title: "About us",
            site_name: "Crustalis",
            detail: Some("Who we are"),
        })
        .unwrap();
        let image = image::load_from_memory(&png).unwrap();

        assert_eq!((image.width(), image.height()), (WIDTH, HEIGHT));
    }

    #[test]
    fn pwa_1_app_icons_are_square_pngs_of_the_asked_size() {
        for size in [180, 512] {
            let image = image::load_from_memory(&app_icon("Crustalis", size).unwrap()).unwrap();

            assert_eq!((image.width(), image.height()), (size, size));
        }
    }

    #[test]
    fn og_1_the_title_is_drawn_with_the_system_fonts() {
        let card = |title| {
            render(&Card {
                title,
                site_name: "Site",
                detail: None,
            })
            .unwrap()
        };

        assert_ne!(card("Hello"), card("A different title"));
    }
}
