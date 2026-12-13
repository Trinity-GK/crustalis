//! A page's Markdown as Typst markup, read the way the site reads it (tables, strikethrough, task
//! lists). Every piece of text is escaped, so what someone wrote is always printed as text and never
//! run as Typst. The hero, call-to-action and gallery blocks print as their text and images; other
//! modules' blocks (a map, a form) are left out, as paper can't show them.

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// The images a body shows, from Markdown and from the core's blocks, in order.
pub fn image_sources(markdown: &str) -> Vec<String> {
    let mut sources: Vec<String> = Vec::new();
    let mut fence: Option<String> = None;

    for event in parser(markdown) {
        match event {
            Event::Start(Tag::Image { dest_url, .. }) => sources.push(dest_url.to_string()),
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(kind))) => fence = Some(kind.to_string()),
            Event::End(TagEnd::CodeBlock) => fence = None,
            Event::Text(text) => match fence.as_deref() {
                Some("hero") => sources.extend(field(&text, "image").map(str::to_owned)),
                Some("gallery") => sources.extend(
                    text.lines()
                        .filter_map(|line| line.split('|').next())
                        .map(str::trim)
                        .filter(|src| !src.is_empty())
                        .map(str::to_owned),
                ),
                _ => {}
            },
            _ => {}
        }
    }
    sources.dedup();
    sources
}

/// `markdown` as Typst markup. `image` names the file an image's address was loaded as, if it was;
/// an image that wasn't prints as its description. `site` makes links within the site absolute.
pub fn to_typst(markdown: &str, image: impl Fn(&str) -> Option<String>, site: &str) -> String {
    let mut out = String::with_capacity(markdown.len() * 2);
    // What closes each open element, innermost last.
    let mut closers: Vec<&'static str> = Vec::new();
    let mut fence: Option<(String, String)> = None;
    let mut picture: Option<(Option<String>, String)> = None;

    for event in parser(markdown) {
        if let Some((_, alt)) = picture.as_mut() {
            match event {
                Event::Text(text) | Event::Code(text) => {
                    alt.push_str(&text);
                    continue;
                }
                Event::End(TagEnd::Image) => {}
                _ => continue,
            }
        }
        if let Some((_, code)) = fence.as_mut() {
            match event {
                Event::Text(text) => {
                    code.push_str(&text);
                    continue;
                }
                Event::End(TagEnd::CodeBlock) => {}
                _ => continue,
            }
        }

        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => closers.push("\n\n"),
                Tag::Heading { level, .. } => {
                    line_start(&mut out);
                    out.push_str(&"=".repeat(depth(level)));
                    out.push(' ');
                    closers.push("\n\n");
                }
                Tag::BlockQuote(_) => {
                    out.push_str("#quote(block: true)[");
                    closers.push("]\n\n");
                }
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(lang) => lang.split_whitespace().next().unwrap_or_default().to_owned(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    fence = Some((lang, String::new()));
                }
                Tag::List(Some(start)) => {
                    out.push_str(&format!("#enum(start: {start},\n"));
                    closers.push(")\n\n");
                }
                Tag::List(None) => {
                    out.push_str("#list(\n");
                    closers.push(")\n\n");
                }
                Tag::Item => {
                    out.push('[');
                    closers.push("],\n");
                }
                Tag::Table(aligns) => {
                    let columns: Vec<&str> = aligns
                        .iter()
                        .map(|align| match align {
                            Alignment::Center => "center",
                            Alignment::Right => "right",
                            _ => "left",
                        })
                        .collect();
                    out.push_str(&format!(
                        "#table(columns: {}, align: ({},),\n",
                        aligns.len().max(1),
                        columns.join(", ")
                    ));
                    closers.push(")\n\n");
                }
                Tag::TableHead => {
                    out.push_str("table.header(");
                    closers.push("),\n");
                }
                Tag::TableRow => closers.push("\n"),
                Tag::TableCell => {
                    out.push('[');
                    closers.push("], ");
                }
                Tag::Emphasis => {
                    out.push_str("#emph[");
                    closers.push("]");
                }
                Tag::Strong => {
                    out.push_str("#strong[");
                    closers.push("]");
                }
                Tag::Strikethrough => {
                    out.push_str("#strike[");
                    closers.push("]");
                }
                Tag::Link { dest_url, .. } => match absolute(&dest_url, site) {
                    Some(url) => {
                        out.push_str(&format!("#link({})[", string(&url)));
                        closers.push("]");
                    }
                    None => closers.push(""),
                },
                Tag::Image { dest_url, .. } => picture = Some((image(&dest_url), String::new())),
                _ => closers.push(""),
            },
            Event::End(end) => match end {
                TagEnd::Image => {
                    if let Some((file, alt)) = picture.take() {
                        out.push_str(&picture_markup(file.as_deref(), &alt));
                    }
                }
                TagEnd::CodeBlock => {
                    if let Some((lang, code)) = fence.take() {
                        out.push_str(&block(&lang, &code, &image));
                    }
                }
                _ => out.push_str(closers.pop().unwrap_or_default()),
            },
            Event::Text(text) => out.push_str(&escape(&text)),
            Event::Code(code) => out.push_str(&format!("#raw({})", string(&code))),
            Event::SoftBreak => out.push(' '),
            Event::HardBreak => out.push_str("\\\n"),
            Event::Rule => out.push_str("#line(length: 100%)\n\n"),
            Event::TaskListMarker(done) => out.push_str(if done { "☑ " } else { "☐ " }),
            _ => {}
        }
    }

    out
}

fn parser(markdown: &str) -> Parser<'_> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);
    Parser::new_ext(markdown, options)
}

/// The page's title is the document's first heading, so the body's start one level below it.
fn depth(level: HeadingLevel) -> usize {
    (level as usize + 1).min(6)
}

fn line_start(out: &mut String) {
    if !(out.is_empty() || out.ends_with('\n') || out.ends_with('[')) {
        out.push('\n');
    }
}

/// A fenced block: one of the core's blocks as text and images, another module's left out, and
/// code as code.
fn block(kind: &str, source: &str, image: &impl Fn(&str) -> Option<String>) -> String {
    match kind {
        "hero" | "cta" => {
            let mut out = String::new();
            if let Some(file) = field(source, "image") {
                out.push_str(&picture_markup(image(file).as_deref(), ""));
                out.push_str("\n\n");
            }
            if let Some(title) = field(source, "title") {
                out.push_str(&format!(
                    "#block(text(size: 1.4em, weight: \"bold\", {}))\n\n",
                    string(title)
                ));
            }
            if let Some(text) = field(source, "text") {
                out.push_str(&escape(text));
                out.push_str("\n\n");
            }
            if let Some((label, _)) = field(source, "button").and_then(|button| button.split_once('|')) {
                out.push_str(&format!("#strong({})\n\n", string(label.trim())));
            }
            out
        }
        "gallery" => {
            let mut out = String::new();
            for line in source.lines() {
                let (src, caption) = line.split_once('|').unwrap_or((line, ""));
                if src.trim().is_empty() {
                    continue;
                }
                out.push_str(&picture_markup(image(src.trim()).as_deref(), caption.trim()));
                out.push_str("\n\n");
            }
            out
        }
        kind if cms_module_pages::support::blocks::is_block(kind) => String::new(),
        lang => format!(
            "#raw(block: true, lang: {}, {})\n\n",
            string(lang),
            string(source.trim_end())
        ),
    }
}

fn picture_markup(file: Option<&str>, alt: &str) -> String {
    match file {
        Some(file) => format!(
            "#image({}, alt: {}, width: 100%)",
            string(&format!("images/{file}")),
            string(alt)
        ),
        None if alt.is_empty() => String::new(),
        None => format!("#emph[{}]", escape(alt)),
    }
}

/// `key: value` from a block's source.
fn field<'a>(source: &'a str, key: &str) -> Option<&'a str> {
    source.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.trim() == key && !value.trim().is_empty()).then(|| value.trim())
    })
}

/// A link a reader can follow from paper: the site's own addresses made whole, anchors within
/// the page dropped.
fn absolute(url: &str, site: &str) -> Option<String> {
    match url {
        "" => None,
        url if url.starts_with('#') => None,
        url if url.starts_with("//") => Some(format!("https:{url}")),
        url if url.starts_with('/') => Some(format!("{}{url}", site.trim_end_matches('/'))),
        url => Some(url.to_owned()),
    }
}

/// Text that Typst prints as it is: every character its markup gives a meaning to is escaped.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut previous = ' ';
    for character in text.chars() {
        let special = matches!(
            character,
            '\\' | '#' | '[' | ']' | '*' | '_' | '`' | '$' | '<' | '>' | '@' | '=' | '-' | '+' | '/' | '~'
        ) || (character == '.' && previous.is_ascii_digit());
        if special {
            out.push('\\');
        }
        out.push(character);
        previous = character;
    }
    out
}

/// A Typst string literal.
pub fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typst(markdown: &str) -> String {
        to_typst(
            markdown,
            |src| (src == "/storage/media/abc/large.png").then(|| "1.png".to_owned()),
            "https://example.test",
        )
    }

    #[test]
    fn text_is_printed_never_run() {
        assert_eq!(
            escape("#set page(width: 1cm) = *bold*"),
            "\\#set page(width: 1cm) \\= \\*bold\\*"
        );
        assert_eq!(escape("1986. A year"), "1986\\. A year");
        assert_eq!(string("say \"hi\" \\ there"), "\"say \\\"hi\\\" \\\\ there\"");
    }

    #[test]
    fn headings_sit_below_the_title_and_lists_tables_and_links_carry_over() {
        let out = typst(
            "# Menu\n\nSoup of the *day*, [see](/pages/soup).\n\n- One\n- Two\n\n| Dish | Price |\n|:--|--:|\n| Soup | 5 |\n",
        );
        assert!(out.starts_with("== Menu\n\n"), "{out}");
        assert!(
            out.contains("Soup of the #emph[day], #link(\"https://example.test/pages/soup\")[see]."),
            "{out}"
        );
        assert!(out.contains("#list(\n[One],\n[Two],\n)"), "{out}");
        assert!(out.contains("#table(columns: 2, align: (left, right,),"), "{out}");
        assert!(out.contains("table.header([Dish], [Price], ),"), "{out}");
        assert!(out.contains("[Soup], [5], "), "{out}");
    }

    #[test]
    fn images_are_loaded_files_or_their_description() {
        let out = typst("![A bowl](/storage/media/abc/large.png)\n\n![Elsewhere](https://cdn.test/x.png)");
        assert!(
            out.contains("#image(\"images/1.png\", alt: \"A bowl\", width: 100%)"),
            "{out}"
        );
        assert!(out.contains("#emph[Elsewhere]"), "{out}");
        assert_eq!(
            image_sources("![a](/one.png)\n\n```gallery\n/two.png | Two\n```\n\n```hero\nimage: /three.png\n```"),
            ["/one.png", "/two.png", "/three.png"]
        );
    }

    #[test]
    fn code_prints_as_code_and_other_blocks_are_left_out() {
        let out = typst("```rust\nfn main() {}\n```\n\n```hero\ntitle: Hello\ntext: Welcome\n```");
        assert!(
            out.contains("#raw(block: true, lang: \"rust\", \"fn main() {}\")"),
            "{out}"
        );
        assert!(
            out.contains("#block(text(size: 1.4em, weight: \"bold\", \"Hello\"))"),
            "{out}"
        );
        assert!(out.contains("Welcome"), "{out}");
    }
}
