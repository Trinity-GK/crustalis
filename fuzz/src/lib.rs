//! What every fuzz target checks about HTML the CMS sends to browsers: only allowed tags, no event
//! handlers or inline styles, and no link or image address a browser would run as script. The HTML
//! is read the way a browser's tokenizer reads it, not by searching the text, so a tag that hides
//! from a string search still counts.

use std::cell::RefCell;

use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{BufferQueue, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts};

/// The tags and attributes a cleaner lets through.
pub struct Allowed<'a> {
    pub tags: &'a [&'a str],
    pub attributes: &'a [&'a str],
}

/// What a page body may hold: the page sanitizer's allowlist (ammonia's defaults, task-list
/// checkboxes and the blocks' classes).
pub const PAGE: Allowed<'static> = Allowed {
    tags: &[
        "a",
        "abbr",
        "acronym",
        "area",
        "article",
        "aside",
        "b",
        "bdi",
        "bdo",
        "blockquote",
        "br",
        "caption",
        "center",
        "cite",
        "code",
        "col",
        "colgroup",
        "data",
        "dd",
        "del",
        "details",
        "dfn",
        "div",
        "dl",
        "dt",
        "em",
        "figcaption",
        "figure",
        "footer",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "header",
        "hgroup",
        "hr",
        "i",
        "img",
        "input",
        "ins",
        "kbd",
        "li",
        "map",
        "mark",
        "nav",
        "ol",
        "p",
        "pre",
        "q",
        "rp",
        "rt",
        "rtc",
        "ruby",
        "s",
        "samp",
        "small",
        "span",
        "strike",
        "strong",
        "sub",
        "summary",
        "sup",
        "table",
        "tbody",
        "td",
        "th",
        "thead",
        "time",
        "tr",
        "tt",
        "u",
        "ul",
        "var",
        "wbr",
    ],
    attributes: &[
        "lang",
        "title",
        "href",
        "hreflang",
        "rel",
        "data-goal",
        "class",
        "dir",
        "cite",
        "align",
        "char",
        "charoff",
        "span",
        "datetime",
        "size",
        "width",
        "height",
        "alt",
        "src",
        "start",
        "summary",
        "colspan",
        "headers",
        "rowspan",
        "scope",
        "type",
        "checked",
        "disabled",
    ],
};

/// What a comment may hold.
pub const COMMENT: Allowed<'static> = Allowed {
    tags: &[
        "p",
        "br",
        "em",
        "strong",
        "code",
        "pre",
        "a",
        "ul",
        "ol",
        "li",
        "blockquote",
    ],
    attributes: &["href", "rel"],
};

/// What an import keeps of a WordPress post before it becomes Markdown.
pub const IMPORT: Allowed<'static> = Allowed {
    tags: &[
        "p",
        "br",
        "a",
        "img",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "ul",
        "ol",
        "li",
        "blockquote",
        "pre",
        "code",
        "em",
        "strong",
        "b",
        "i",
        "del",
        "s",
        "table",
        "thead",
        "tbody",
        "tr",
        "th",
        "td",
        "figure",
        "figcaption",
        "hr",
    ],
    attributes: &["href", "title", "src", "alt"],
};

/// Panics, naming what got through, unless `html` keeps to `allowed`.
pub fn assert_safe(html: &str, allowed: &Allowed<'_>) {
    let problems = problems(html, allowed);
    assert!(problems.is_empty(), "{}\n\nin: {html}", problems.join("\n"));
}

/// Everything in `html` that `allowed` doesn't let through.
pub fn problems(html: &str, allowed: &Allowed<'_>) -> Vec<String> {
    let sink = Sink {
        allowed,
        problems: RefCell::new(Vec::new()),
    };
    let tokenizer = Tokenizer::new(sink, TokenizerOpts::default());
    let input = BufferQueue::default();
    input.push_back(StrTendril::from_slice(html));
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.problems.into_inner()
}

struct Sink<'a> {
    allowed: &'a Allowed<'a>,
    problems: RefCell<Vec<String>>,
}

impl TokenSink for Sink<'_> {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let Token::TagToken(tag) = token else {
            return TokenSinkResult::Continue;
        };
        if tag.kind == TagKind::EndTag {
            return TokenSinkResult::Continue;
        }
        let mut problems = self.problems.borrow_mut();
        if !self.allowed.tags.contains(&&*tag.name) {
            problems.push(format!("<{}> got through", tag.name));
        }
        for attribute in &tag.attrs {
            let name = &*attribute.name.local;
            if !self.allowed.attributes.contains(&name) {
                problems.push(format!("<{} {name}> got through", tag.name));
            }
            if matches!(name, "href" | "src" | "cite" | "action" | "formaction" | "xlink:href")
                && runs_script(&attribute.value)
            {
                problems.push(format!("<{} {name}=\"{}\"> got through", tag.name, attribute.value));
            }
        }
        TokenSinkResult::Continue
    }
}

/// Whether a browser would treat `address` as a script or data address: it reads past leading
/// spaces and control characters and ignores tabs and newlines inside the scheme.
fn runs_script(address: &str) -> bool {
    let scheme: String = address
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .take_while(|c| *c != ':' && *c != '/' && *c != '?' && *c != '#')
        .collect::<String>()
        .to_ascii_lowercase();
    let has_colon = address
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .skip_while(|c| *c <= ' ')
        .nth(scheme.chars().count())
        == Some(':');
    has_colon && matches!(scheme.as_str(), "javascript" | "vbscript" | "data")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_a_browser_would_run() {
        assert!(problems("<p>javascript:alert(1)</p>", &COMMENT).is_empty());
        assert!(!problems("<a href=\" java\tscript:alert(1)\">x</a>", &COMMENT).is_empty());
        assert!(!problems("<p onclick=x>y</p>", &COMMENT).is_empty());
        assert!(!problems("<img src=x>", &COMMENT).is_empty());
        assert!(problems("<a href=\"/javascript:x\">ok</a>", &COMMENT).is_empty());
    }
}
