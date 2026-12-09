//! Checks a page or entry before it's published: missing alt text, skipped headings, vague links,
//! search snippets that don't fit, walls of text and links to pages that aren't live. The rules run
//! on the body as the site renders it, so the editor's Checks panel, the save and anything else that
//! writes content see the same problems. Modules add their own with
//! [`Module::content_checks`](crate::modules::Module::content_checks). See docs/content.md.

use scraper::{ElementRef, Html, Selector};
use serde::Serialize;
use ts_rs::TS;

use crate::models::Page;
use crate::support::content_types::{self, ContentType};
use crate::support::i18n::{self, LocaleConfig};
use crate::support::markdown;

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

/// What the checks look at: the fields as the editor has them, saved or not.
#[derive(Debug, Default, Clone)]
pub struct Draft {
    pub title: String,
    pub body: String,
    pub excerpt: Option<String>,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub has_share_image: bool,
    /// Whether the site draws a share card for it (`/og/`); pages and entries always get one.
    pub has_generated_card: bool,
}

/// A draft with its body rendered as the site renders it.
pub struct Content {
    pub draft: Draft,
    pub html: Html,
}

impl Content {
    pub fn new(draft: Draft) -> Self {
        let html = Html::parse_fragment(&markdown::to_safe_html(&draft.body));
        Self { draft, html }
    }

    /// Elements matching a CSS selector, such as `content.select("img")`.
    pub fn select<'a>(&'a self, selector: &str) -> Vec<ElementRef<'a>> {
        match Selector::parse(selector) {
            Ok(selector) => self.html.select(&selector).collect(),
            Err(_) => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Severity {
    Warning,
    Error,
}

/// One problem: which rule found it, how bad it is, what's wrong and how to fix it. `message` and
/// `hint` are English with `:name` placeholders until [`translated`] fills them in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Problem {
    pub rule: String,
    pub severity: Severity,
    pub message: String,
    pub hint: String,
    #[serde(skip)]
    #[ts(skip)]
    pub params: Vec<(String, String)>,
}

impl Problem {
    pub fn error(rule: &str, message: &str, hint: &str) -> Self {
        Self::new(rule, Severity::Error, message, hint)
    }

    pub fn warning(rule: &str, message: &str, hint: &str) -> Self {
        Self::new(rule, Severity::Warning, message, hint)
    }

    fn new(rule: &str, severity: Severity, message: &str, hint: &str) -> Self {
        Self {
            rule: rule.to_owned(),
            severity,
            message: message.to_owned(),
            hint: hint.to_owned(),
            params: Vec::new(),
        }
    }

    /// Fills `:name` in the message and hint once translated.
    pub fn with(mut self, name: &str, value: impl ToString) -> Self {
        self.params.push((name.to_owned(), value.to_string()));
        self
    }

    fn translated(mut self, locale: &str) -> Self {
        let params: Vec<(&str, &str)> = self.params.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        self.message = i18n::translate_with(locale, &self.message, &params);
        self.hint = i18n::translate_with(locale, &self.hint, &params);
        self
    }
}

pub fn has_errors(problems: &[Problem]) -> bool {
    problems.iter().any(|problem| problem.severity == Severity::Error)
}

/// Every check, the core's and the modules', in the current request's language.
pub async fn run(draft: Draft) -> laravel::Result<Vec<Problem>> {
    // The parsed body can't cross an await, so everything that reads it runs first.
    let (mut problems, hrefs) = {
        let content = Content::new(draft);
        let mut problems = rules(&content);
        problems.extend(crate::modules::content_problems(&content, &laravel::config()));
        (problems, hrefs(&content))
    };
    problems.extend(internal_links(&hrefs).await?);

    let locale = i18n::current();
    Ok(problems
        .into_iter()
        .map(|problem| problem.translated(&locale))
        .collect())
}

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

/// Links to the site's own pages and entries that don't exist, are trashed or aren't live yet.
/// Links with a language prefix are left alone: translations have addresses of their own.
pub async fn internal_links(hrefs: &[String]) -> laravel::Result<Vec<Problem>> {
    let mut problems = Vec::new();

    for href in hrefs {
        let Some((kind, address)) = internal_target(href) else {
            continue;
        };

        let target = Page::on_site()
            .filter(
                Page::content_type.eq(kind.key)
                    & (Page::path.eq(address.clone()) | (Page::path.eq("") & Page::slug.eq(address.clone()))),
            )
            .first()
            .await?;

        match target {
            None => problems.push(
                Problem::error(
                    "link-missing",
                    "A link goes to a page that doesn't exist: :href",
                    "Fix the address, or link to another page.",
                )
                .with("href", href),
            ),
            Some(page) if page.is_trashed() => problems.push(
                Problem::error(
                    "link-missing",
                    "A link goes to a page in the trash: :href",
                    "Restore that page, or link to another one.",
                )
                .with("href", href),
            ),
            Some(page) if !page.is_live() => problems.push(
                Problem::warning(
                    "link-unpublished",
                    "A link goes to a page that isn't published: :href",
                    "Publish “:title” first, or visitors get a “not found” page.",
                )
                .with("href", href)
                .with("title", page.title),
            ),
            Some(_) => {}
        }
    }

    Ok(problems)
}

/// Every link's address, once each.
pub fn hrefs(content: &Content) -> Vec<String> {
    let mut hrefs: Vec<String> = Vec::new();
    for link in content.select("a[href]") {
        let href = link.attr("href").unwrap_or_default().to_owned();
        if !hrefs.contains(&href) {
            hrefs.push(href);
        }
    }
    hrefs
}

/// `/pages/about/team` or `https://this-site/blog/hello#top` → the type and the address.
fn internal_target(href: &str) -> Option<(&'static ContentType, String)> {
    let base = crate::support::seo::site_base();
    let path = href.strip_prefix(base.trim_end_matches('/')).unwrap_or(href);
    if !path.starts_with('/') || path.starts_with("//") {
        return None;
    }
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let mut segments = path.trim_matches('/').splitn(2, '/');
    let prefix = segments.next()?;
    let address = segments.next()?.trim_end_matches('/');

    let locales = laravel::config().section::<LocaleConfig>().supported();
    if locales.iter().any(|locale| locale == prefix) || address.is_empty() {
        return None;
    }

    content_types::ALL
        .into_iter()
        .find(|kind| kind.prefix == prefix)
        .map(|kind| (kind, address.to_owned()))
}

/// Refuses to publish a draft with errors when the site's settings say so; otherwise the editor
/// asks before publishing and this lets it through.
pub async fn guard_publishing(draft: Draft) -> laravel::Result<()> {
    if blocks_publishing(draft).await? {
        laravel::validation::invalid!(status => "Fix the errors in the Checks panel before publishing.");
    }

    Ok(())
}

/// Whether the site's settings keep this draft from being published: imports save it as a draft.
pub async fn blocks_publishing(draft: Draft) -> laravel::Result<bool> {
    Ok(crate::support::settings::current().await?.block_publishing_with_errors && has_errors(&run(draft).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn links_are_collected_once_each() {
        assert_eq!(
            hrefs(&content("[a](/pages/a) [b](/pages/a) [c](https://example.com)")),
            ["/pages/a", "https://example.com"]
        );
    }
}
