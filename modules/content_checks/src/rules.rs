//! The editor's built-in checks: missing alt text, skipped headings, empty or vague links, search
//! snippets that don't fit, walls of text and a missing share image. Links to the site's own pages
//! are the kernel's check (`support::content_checks::internal_links`).

use scraper::{ElementRef, Selector};

use cms_module_pages::hooks::{Content, Problem};

/// Search results cut titles and descriptions at about these lengths.
pub const TITLE_LIMIT: usize = 60;
pub const DESCRIPTION_LIMIT: usize = 160;
/// Words in a paragraph before it reads as a wall of text; CJK text counts characters instead.
pub const PARAGRAPH_WORDS: usize = 150;
pub const PARAGRAPH_CHARS: usize = 300;

const VAGUE_LINKS: &[&str] = &[
    "click here",
    "here",
    "click",
    "read more",
    "more",
    "link",
    "this",
    "this page",
    "learn more",
    "こちら",
    "ここ",
    "こちらをクリック",
    "詳細",
    "詳しくはこちら",
];

/// The rules that need nothing but the content.
pub fn rules(content: &Content) -> Vec<Problem> {
    [images, headings, links, seo, paragraphs, share_image]
        .iter()
        .flat_map(|rule| rule(content))
        .collect()
}

fn text_of(element: &ElementRef<'_>) -> String {
    element
        .text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn images(content: &Content) -> Vec<Problem> {
    content
        .select("img")
        .iter()
        .filter(|image| image.attr("alt").is_none_or(|alt| alt.trim().is_empty()))
        .map(|image| {
            Problem::error(
                "image-alt",
                "An image has no alt text: :src",
                "Describe the image in the brackets: ![What it shows](…). Screen readers and search engines read it.",
            )
            .with("src", image.attr("src").unwrap_or_default())
        })
        .collect()
}

/// The page's title is its h1, so the body starts below it.
pub fn headings(content: &Content) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut previous = 1;

    for heading in content.select("h1, h2, h3, h4, h5, h6") {
        let level: usize = heading.value().name()[1..].parse().unwrap_or(2);
        let text = text_of(&heading);

        if level == 1 {
            problems.push(
                Problem::warning(
                    "heading-h1",
                    "More than one h1: “:text”",
                    "The title is the page's h1. Start the body's headings at ## (h2).",
                )
                .with("text", &text),
            );
        } else if level > previous + 1 {
            problems.push(
                Problem::warning(
                    "heading-skip",
                    "A heading skips from h:from to h:to: “:text”",
                    "Use one more # than the heading above it, so the outline has no gaps.",
                )
                .with("from", previous)
                .with("to", level)
                .with("text", &text),
            );
        }
        previous = level;
    }

    problems
}

pub fn links(content: &Content) -> Vec<Problem> {
    let mut problems = Vec::new();

    for link in content.select("a") {
        let text = text_of(&link);
        let href = link.attr("href").unwrap_or_default();
        let has_image_text = link
            .select(&Selector::parse("img[alt]").expect("valid selector"))
            .any(|image| !image.attr("alt").unwrap_or_default().trim().is_empty());

        if href.trim().is_empty() {
            problems.push(
                Problem::error(
                    "link-empty",
                    "A link goes nowhere: “:text”",
                    "Add the address in the brackets: [text](https://…).",
                )
                .with("text", &text),
            );
        } else if text.is_empty() && !has_image_text {
            problems.push(
                Problem::error(
                    "link-empty",
                    "A link has no text: :href",
                    "Write what the link leads to in the brackets: [Pricing](:href).",
                )
                .with("href", href),
            );
        } else if is_vague(&text) {
            problems.push(
                Problem::warning(
                    "link-vague",
                    "A link's text doesn't say where it goes: “:text”",
                    "Use words that make sense on their own, like “Read the pricing guide”.",
                )
                .with("text", &text),
            );
        }
    }

    problems
}

fn is_vague(text: &str) -> bool {
    let text = text.trim().trim_end_matches(['.', '!', '…', '。']).to_lowercase();
    VAGUE_LINKS.contains(&text.as_str())
}

fn filled(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|value| !value.is_empty())
}

pub fn seo(content: &Content) -> Vec<Problem> {
    let draft = &content.draft;
    let mut problems = Vec::new();
    let title = filled(&draft.seo_title).unwrap_or(draft.title.trim());
    let description = filled(&draft.seo_description).or(filled(&draft.excerpt));

    if title.chars().count() > TITLE_LIMIT {
        problems.push(
            Problem::warning(
                "seo-title-length",
                "The search title is :count characters; results cut it at about :limit.",
                "Write a shorter search title under Search and sharing.",
            )
            .with("count", title.chars().count())
            .with("limit", TITLE_LIMIT),
        );
    }

    match description {
        None => problems.push(Problem::warning(
            "seo-description",
            "There's no description for search results.",
            "Write one under Search and sharing, or an excerpt: one or two sentences on what the page offers.",
        )),
        Some(description) if description.chars().count() > DESCRIPTION_LIMIT => problems.push(
            Problem::warning(
                "seo-description-length",
                "The description is :count characters; results cut it at about :limit.",
                "Shorten the description (or the excerpt) under Search and sharing.",
            )
            .with("count", description.chars().count())
            .with("limit", DESCRIPTION_LIMIT),
        ),
        Some(_) => {}
    }

    problems
}

pub fn paragraphs(content: &Content) -> Vec<Problem> {
    content
        .select("p")
        .iter()
        .filter_map(|paragraph| {
            let text = text_of(paragraph);
            let words = text.split_whitespace().count();
            let chars = text.chars().filter(|c| !c.is_whitespace()).count();
            let cjk = text.chars().any(is_cjk);
            let too_long = if cjk {
                chars > PARAGRAPH_CHARS
            } else {
                words > PARAGRAPH_WORDS
            };

            too_long.then(|| {
                Problem::warning(
                    "paragraph-length",
                    "A paragraph is very long: “:start…”",
                    "Split it into shorter paragraphs, or turn part of it into a list.",
                )
                .with("start", text.chars().take(40).collect::<String>())
            })
        })
        .collect()
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}')
}

pub fn share_image(content: &Content) -> Vec<Problem> {
    if content.draft.has_share_image || content.draft.has_generated_card {
        return Vec::new();
    }

    vec![Problem::warning(
        "share-image",
        "There's no share image for link previews.",
        "Choose one under Search and sharing.",
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use cms_module_pages::support::content_checks::{Draft, Severity};

    fn content(body: &str) -> Content {
        Content::new(Draft {
            title: "A page".to_owned(),
            body: body.to_owned(),
            excerpt: Some("What the page offers.".to_owned()),
            has_generated_card: true,
            ..Draft::default()
        })
    }

    fn rules_of(problems: &[Problem]) -> Vec<&str> {
        problems.iter().map(|problem| problem.rule.as_str()).collect()
    }

    #[test]
    fn images_need_alt_text() {
        let found = images(&content("![](/a.png) ![A cat](/b.png) ![  ](/c.png)"));
        assert_eq!(rules_of(&found), ["image-alt", "image-alt"]);
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(found[0].params, [("src".to_owned(), "/a.png".to_owned())]);
    }

    #[test]
    fn headings_start_at_h2_and_skip_no_level() {
        assert!(headings(&content("## One\n\n### Two\n\n## Three\n\n### Four")).is_empty());

        let found = headings(&content("# Again\n\n## Fine\n\n#### Skipped"));
        assert_eq!(rules_of(&found), ["heading-h1", "heading-skip"]);
        assert!(found.iter().all(|problem| problem.severity == Severity::Warning));
        assert!(found[1].params.contains(&("from".to_owned(), "2".to_owned())));
        assert!(found[1].params.contains(&("to".to_owned(), "4".to_owned())));

        assert_eq!(rules_of(&headings(&content("### Too deep"))), ["heading-skip"]);
    }

    #[test]
    fn links_need_an_address_and_telling_text() {
        assert!(links(&content("[the pricing guide](/pages/pricing) [![Logo](/l.png)](/)")).is_empty());

        let found = links(&content("[Click here](/a) [read more…](/b) [こちら](/c) [](/d)"));
        assert_eq!(
            rules_of(&found),
            ["link-vague", "link-vague", "link-vague", "link-empty"]
        );
        assert_eq!(found[3].severity, Severity::Error);
    }

    #[test]
    fn search_titles_and_descriptions_fit_the_results() {
        assert!(seo(&content("Hi")).is_empty());

        let mut draft = content("Hi").draft;
        draft.excerpt = None;
        draft.seo_title = Some("x".repeat(TITLE_LIMIT + 1));
        assert_eq!(
            rules_of(&seo(&Content::new(draft.clone()))),
            ["seo-title-length", "seo-description"]
        );

        draft.seo_title = None;
        draft.seo_description = Some("y".repeat(DESCRIPTION_LIMIT + 1));
        assert_eq!(rules_of(&seo(&Content::new(draft))), ["seo-description-length"]);
    }

    #[test]
    fn long_paragraphs_are_flagged() {
        assert!(paragraphs(&content(&"word ".repeat(PARAGRAPH_WORDS))).is_empty());
        assert_eq!(
            rules_of(&paragraphs(&content(&"word ".repeat(PARAGRAPH_WORDS + 1)))),
            ["paragraph-length"]
        );
        assert_eq!(
            rules_of(&paragraphs(&content(&"文".repeat(PARAGRAPH_CHARS + 1)))),
            ["paragraph-length"]
        );
    }

    #[test]
    fn a_share_image_is_needed_only_without_a_card() {
        assert!(share_image(&content("Hi")).is_empty());

        let mut draft = content("Hi").draft;
        draft.has_generated_card = false;
        assert_eq!(rules_of(&share_image(&Content::new(draft.clone()))), ["share-image"]);

        draft.has_share_image = true;
        assert!(share_image(&Content::new(draft)).is_empty());
    }
}
