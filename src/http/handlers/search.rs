//! Site search at `/search?q=…`, over live pages in the visitor's language: a page's translation
//! when it has one, otherwise the original. Uses the framework's search (`SEARCH_ENGINE`: the
//! database by default; Meilisearch or Typesense add typo tolerance without code changes).

use std::collections::{BTreeMap, BTreeSet};

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::models::{LocalizedPage, Page as CmsPage, PageTranslation};
use crate::support::i18n::{self, LocaleConfig};
use crate::support::{seo, sites};

const LIMIT: u64 = 20;
const MIN_LENGTH: usize = 2;

#[laravel::query]
pub struct SearchQuery {
    #[default]
    #[validate(max_length(100))]
    q: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    /// Plain text around the first match (never HTML).
    pub snippet: String,
}

pub async fn index(Query(query): Query<SearchQuery>) -> laravel::Result<Page> {
    seo::describe(&i18n::trans("Search"), None).await?;
    // Result pages are endless variations of the same content: keep them out of search engines.
    seo::hide_from_search();

    let q = query.q.trim().to_owned();
    let results = match q.chars().count() >= MIN_LENGTH {
        true => search(&q, &i18n::current()).await?,
        false => Vec::new(),
    };

    Ok(inertia::render("Search", props! { q, results }))
}

async fn search(q: &str, locale: &str) -> laravel::Result<Vec<SearchResult>> {
    let original_locale = laravel::config().section::<LocaleConfig>().content_default();
    let mut found: Vec<LocalizedPage> = Vec::new();
    let mut seen = BTreeSet::new();

    // Matches in the visitor's language come first...
    if locale != original_locale {
        let translations = PageTranslation::search(q)
            .filter(PageTranslation::site_id.eq(sites::current_id()))
            .filter(PageTranslation::locale.eq(locale))
            .limit(LIMIT)
            .get()
            .await?;
        let live = live_pages(translations.iter().map(|translation| translation.page_id).collect()).await?;

        for translation in &translations {
            if let Some(page) = live.get(&translation.page_id)
                && seen.insert(page.id)
            {
                found.push(LocalizedPage::translated(page.clone(), translation));
            }
        }
    }

    // ...then pages matching in their original language, shown in the visitor's language if they
    // have a translation.
    // The index covers every site and doesn't know about schedules: only this site's live pages.
    let originals = CmsPage::search(q)
        .filter(CmsPage::site_id.eq(sites::current_id()))
        .filter(CmsPage::published_at.le(laravel::now().timestamp()))
        .limit(LIMIT)
        .get()
        .await?;
    let ids: Vec<u64> = originals.iter().map(|page| page.id).collect();
    let translations = PageTranslation::query()
        .filter(PageTranslation::locale.eq(locale) & PageTranslation::page_id.is_in(ids))
        .get()
        .await?;

    for page in originals {
        if seen.insert(page.id) {
            found.push(LocalizedPage::best(page, &translations, locale));
        }
    }

    found.truncate(LIMIT as usize);

    Ok(found
        .into_iter()
        .map(|result| SearchResult {
            snippet: snippet(&result.page, q),
            title: result.page.title,
            url: result.url,
        })
        .collect())
}

async fn live_pages(ids: Vec<u64>) -> laravel::Result<BTreeMap<u64, CmsPage>> {
    Ok(CmsPage::live()
        .filter(CmsPage::id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|page| (page.id, page))
        .collect())
}

/// About 180 characters of plain text around the first match in the body, or the excerpt when the
/// match is only in the title.
fn snippet(page: &CmsPage, q: &str) -> String {
    let body = plain_text(&page.body);

    let Some(at) = find_ignoring_case(&body, q) else {
        return page
            .excerpt
            .clone()
            .filter(|excerpt| !excerpt.trim().is_empty())
            .unwrap_or_else(|| truncate(&body, 0, 180));
    };

    let start = body[..at].char_indices().rev().nth(60).map_or(0, |(index, _)| index);
    truncate(&body, start, 180)
}

/// Where `needle` first appears in `text`, ignoring case, as a byte offset into `text`. Lowercasing
/// can change a character's length (`İ` grows, the Kelvin sign shrinks), so each byte of the
/// lowercased text remembers where its character starts in the original.
fn find_ignoring_case(text: &str, needle: &str) -> Option<usize> {
    let mut lower = String::with_capacity(text.len());
    let mut origin = Vec::with_capacity(text.len());
    for (index, char) in text.char_indices() {
        for lowered in char.to_lowercase() {
            lower.push(lowered);
            origin.extend(std::iter::repeat_n(index, lowered.len_utf8()));
        }
    }

    lower.find(&needle.to_lowercase()).map(|at| origin[at])
}

fn truncate(text: &str, start: usize, chars: usize) -> String {
    let rest = &text[start..];
    let mut out: String = rest.chars().take(chars).collect();

    if start > 0 {
        out.insert(0, '…');
    }
    if rest.chars().count() > chars {
        out.push('…');
    }

    out
}

/// Markdown without its markup, on one line: good enough for a snippet.
fn plain_text(markdown: &str) -> String {
    let mut text = String::with_capacity(markdown.len());
    // A link's `(url)` right after its `[text]` is dropped.
    let mut after_link_text = false;
    let mut in_url = false;

    for line in markdown.lines() {
        // List markers like `- `, `+ ` or `1. ` at the start of a line.
        let line = line.trim_start();
        let line = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("+ "))
            .or_else(|| {
                let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
                (digits > 0).then(|| line[digits..].strip_prefix(". ")).flatten()
            })
            .unwrap_or(line);

        for c in line.chars() {
            let closes_link_text = c == ']';
            match c {
                '(' if after_link_text => in_url = true,
                ')' if in_url => in_url = false,
                _ if in_url => {}
                '#' | '*' | '_' | '`' | '>' | '[' | ']' | '!' | '|' => {}
                c if c.is_whitespace() => text.push(' '),
                _ => text.push(c),
            }
            after_link_text = closes_link_text;
        }
        text.push(' ');
    }

    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::{find_ignoring_case, plain_text, truncate};

    #[test]
    fn markdown_becomes_one_line_of_text() {
        assert_eq!(
            plain_text(
                "## Hello\n\nWe build **fast** sites. See [the docs](https://x.test/a).\n\n- Rust\n2. Vue - fast"
            ),
            "Hello We build fast sites. See the docs. Rust Vue - fast"
        );
    }

    #[test]
    fn snippets_survive_text_that_changes_length_when_lowercased() {
        // Dotted capital I, the Kelvin sign and capital sharp s.
        let text = "\u{130}\u{130} \u{212A} \u{1E9E} ééé";

        assert_eq!(find_ignoring_case(text, "ÉÉ"), text.find("éé"));
        assert_eq!(find_ignoring_case(text, "k"), text.find('\u{212A}'));
        assert_eq!(find_ignoring_case(text, "nope"), None);
    }

    #[test]
    fn long_text_is_cut_with_ellipses() {
        assert_eq!(truncate("abcdef", 2, 2), "…cd…");
        assert_eq!(truncate("abc", 0, 5), "abc");
    }
}
