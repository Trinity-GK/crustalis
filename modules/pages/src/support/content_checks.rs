//! Checks a page or entry before it's published. The rules run on the body as the site renders it,
//! so the editor's Checks panel, the save and anything else that writes content see the same
//! problems. The kernel checks links to the site's own pages; the rest come from modules through
//! [`PageHooks::content_checks`](crate::hooks::PageHooks::content_checks): the content_checks module's
//! alt text, headings, vague links, search snippets, walls of text and share image, and plugins'.
//! See docs/content.md.

use scraper::{ElementRef, Html, Selector};
use serde::Serialize;
use ts_rs::TS;

use crate::models::Page;
use crate::support::content_types::{self, ContentType};
use crate::support::markdown;
use cms_kernel::support::i18n::{self};

/// What the checks look at: the fields as the editor has them, saved or not.
#[derive(Debug, Default, Clone)]
pub struct Draft {
    pub title: String,
    pub body: String,
    pub excerpt: Option<String>,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub has_share_image: bool,
    /// Whether a module draws a share card for it (`seo::draws_share_cards`).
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
        let problems = crate::hooks::content_problems(&content, &laravel::config());
        (problems, hrefs(&content))
    };
    problems.extend(internal_links(&hrefs).await?);

    let locale = i18n::current();
    Ok(problems
        .into_iter()
        .map(|problem| problem.translated(&locale))
        .collect())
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
    let base = cms_kernel::support::seo::site_base();
    let path = href.strip_prefix(base.trim_end_matches('/')).unwrap_or(href);
    if !path.starts_with('/') || path.starts_with("//") {
        return None;
    }
    let path = path.split(['?', '#']).next().unwrap_or_default().trim_matches('/');
    // A link in another language has an address of its own; one naming the default language is
    // checked like a link without the prefix.
    let path = match path.split_once('/') {
        Some((first, rest)) if let Some(locale) = crate::support::addresses::locale_of(first) => {
            match locale == cms_kernel::support::i18n::locales().content_default() {
                true => rest,
                false => return None,
            }
        }
        _ => path,
    };
    let (prefix, address) = path.split_once('/')?;
    let address = address.trim_end_matches('/');
    if address.is_empty() {
        return None;
    }

    content_types::all()
        .into_iter()
        .find(|kind| kind.prefix == prefix)
        .map(|kind| (kind, address.to_owned()))
}

/// What the checks see of a saved page or entry.
pub fn saved_draft(page: &Page) -> Draft {
    Draft {
        title: page.title.clone(),
        body: page.body.clone(),
        excerpt: page.excerpt.clone(),
        seo_title: page.seo_title.clone(),
        seo_description: page.seo_description.clone(),
        has_share_image: page.seo_image_id.is_some(),
        has_generated_card: cms_kernel::support::seo::draws_share_cards(),
    }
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
    Ok(cms_kernel::support::settings::current()
        .await?
        .block_publishing_with_errors
        && has_errors(&run(draft).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_collected_once_each() {
        let content = Content::new(Draft {
            body: "[a](/pages/a) [b](/pages/a) [c](https://example.com)".to_owned(),
            ..Draft::default()
        });
        assert_eq!(hrefs(&content), ["/pages/a", "https://example.com"]);
    }
}
