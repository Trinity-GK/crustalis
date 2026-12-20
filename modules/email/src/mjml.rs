//! MJML to HTML, and the `{{ name }}` placeholders templates are written with.
//!
//! Placeholders are filled in two passes. `{{ style.* }}` comes from the site's email style and is
//! put into the MJML before compiling, so sizes and colours reach `mrml`'s layout maths. Everything
//! else is filled into the compiled HTML for each recipient, escaped. There is no logic: no loops,
//! conditions or includes, so a template can't do more than show the values it's given.

use std::collections::{BTreeMap, BTreeSet};

use cms_kernel::modules::escape;
use serde::Serialize;
use ts_rs::TS;

/// Gmail clips longer messages behind a "View entire message" link.
pub const CLIP_BYTES: usize = 102 * 1024;

/// A problem with a template's MJML, by line where `mrml` says where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "EmailProblem")]
pub struct Problem {
    pub line: Option<usize>,
    pub message: String,
}

impl Problem {
    fn new(line: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

/// Values for a template's placeholders: text is escaped, HTML (such as a campaign's body, already
/// sanitized) goes in as it is.
#[derive(Debug, Clone, Default)]
pub struct Values {
    text: BTreeMap<String, String>,
    html: BTreeMap<String, String>,
}

impl Values {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn text(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.text.insert(name.into(), value.into());
        self
    }

    /// Trusted HTML, such as Markdown already through the sanitizer.
    pub fn html(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.html.insert(name.into(), value.into());
        self
    }

    /// Text values from a JSON object; nested objects become `outer.inner`.
    pub fn from_json(value: &serde_json::Value) -> Self {
        let mut values = Self::new();
        flatten("", value, &mut values.text);
        values
    }

    /// A value as given, text or HTML.
    pub fn get(&self, name: &str) -> Option<String> {
        self.text.get(name).or_else(|| self.html.get(name)).cloned()
    }

    pub fn has(&self, name: &str) -> bool {
        self.text.contains_key(name) || self.html.contains_key(name)
    }

    fn escaped(&self, name: &str) -> String {
        match (self.html.get(name), self.text.get(name)) {
            (Some(html), _) => html.clone(),
            (None, Some(text)) => escape(text),
            (None, None) => String::new(),
        }
    }

    fn plain(&self, name: &str) -> String {
        self.text.get(name).cloned().unwrap_or_default()
    }
}

fn flatten(prefix: &str, value: &serde_json::Value, into: &mut BTreeMap<String, String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                let name = match prefix.is_empty() {
                    true => key.clone(),
                    false => format!("{prefix}.{key}"),
                };
                flatten(&name, value, into);
            }
        }
        serde_json::Value::String(text) => {
            into.insert(prefix.to_owned(), text.clone());
        }
        serde_json::Value::Null => {}
        other => {
            into.insert(prefix.to_owned(), other.to_string());
        }
    }
}

/// The placeholder names in `source`, in order of first use, without `style.*`.
pub fn variables(source: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut names = Vec::new();
    for (_, name, _) in placeholders(source) {
        if !name.starts_with("style.") && seen.insert(name.to_owned()) {
            names.push(name.to_owned());
        }
    }
    names
}

/// Each `{{ name }}` in `source`: where it starts, the name, and where it ends.
fn placeholders(source: &str) -> Vec<(usize, &str, usize)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(open) = source[from..].find("{{").map(|at| at + from) {
        let Some(close) = source[open + 2..].find("}}").map(|at| at + open + 2) else {
            break;
        };
        let name = source[open + 2..close].trim();
        if is_name(name) {
            found.push((open, name, close + 2));
            from = close + 2;
        } else {
            from = open + 2;
        }
    }
    found
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
        && !name.starts_with('.')
        && !name.ends_with('.')
}

/// `source` with each `{{ name }}` replaced by `value` as it is (HTML stays HTML).
pub fn fill_placeholder(source: &str, name: &str, value: &str) -> String {
    fill(source, |found| (found == name).then(|| value.to_owned()))
}

/// `source` with each placeholder replaced by what `value` returns for its name.
fn fill(source: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(source.len());
    let mut last = 0;
    for (start, name, end) in placeholders(source) {
        if let Some(value) = value(name) {
            out.push_str(&source[last..start]);
            out.push_str(&value);
            last = end;
        }
    }
    out.push_str(&source[last..]);
    out
}

/// The style's values put into the MJML (escaped: they go into attributes and text).
pub fn apply_style(source: &str, style: &BTreeMap<&'static str, String>) -> String {
    fill(source, |name| {
        let key = name.strip_prefix("style.")?;
        Some(escape(style.get(key).map_or("", String::as_str)))
    })
}

/// Adds a preview line (the text mail apps show after the subject) to the MJML's head.
pub fn with_preheader(source: &str, preheader: &str) -> String {
    if preheader.trim().is_empty() {
        return source.to_owned();
    }
    let preview = format!("<mj-preview>{}</mj-preview>", escape(preheader.trim()));
    if let Some(at) = source.find("<mj-head>") {
        let at = at + "<mj-head>".len();
        return format!("{}{preview}{}", &source[..at], &source[at..]);
    }
    match source
        .find("<mjml")
        .and_then(|at| source[at..].find('>').map(|end| at + end + 1))
    {
        Some(at) => format!("{}<mj-head>{preview}</mj-head>{}", &source[..at], &source[at..]),
        None => source.to_owned(),
    }
}

/// Compiles MJML (with the style already in it) to HTML. Placeholders other than `style.*` pass
/// through untouched for [`fill_html`].
pub fn compile(source: &str) -> Result<String, Problem> {
    let parsed = mrml::parse(source).map_err(|error| parse_problem(source, &error))?;
    // `mrml` skips elements it doesn't know with a warning; a template would silently lose them.
    if let Some(warning) = parsed
        .warnings
        .iter()
        .find(|warning| matches!(warning.kind, mrml::prelude::parser::WarningKind::UnexpectedElement))
    {
        let at = warning.span.start.min(source.len());
        let name: String = source
            .get(at..)
            .unwrap_or_default()
            .trim_start_matches('<')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        return Err(Problem::new(
            Some(line_of(source, at)),
            format!("<{name}> isn't supported here, or isn't an MJML element."),
        ));
    }
    let html = parsed
        .element
        .render(&mrml::prelude::render::RenderOptions::default())
        .map_err(|error| Problem::new(None, error.to_string()))?;
    // Elements `mrml` doesn't know are passed through as they are, where mail apps ignore them.
    if let Some(at) = html.find("<mj-") {
        let name: String = html[at + 1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        let line = source.find(&format!("<{name}")).map(|at| line_of(source, at));
        return Err(Problem::new(
            line,
            format!("<{name}> isn't supported here, or isn't an MJML element."),
        ));
    }

    let missing: Vec<String> = variables(source)
        .into_iter()
        .filter(|name| !variables(&html).contains(name))
        .collect();
    match missing.is_empty() {
        true => Ok(html),
        false => Err(Problem::new(
            None,
            format!(
                "These placeholders were dropped while compiling, so they can't be filled in: {}. Put them inside text, a button or a link.",
                missing.join(", ")
            ),
        )),
    }
}

/// Warnings worth showing beside a template that compiled.
pub fn warnings(source: &str, html: &str) -> Vec<Problem> {
    let mut warnings = Vec::new();
    if html.len() > CLIP_BYTES {
        warnings.push(Problem::new(
            None,
            format!(
                "The email is {} KB; Gmail clips messages over 102 KB.",
                html.len().div_ceil(1024)
            ),
        ));
    }
    let mut from = 0;
    while let Some(at) = source[from..].find("<mj-image").map(|at| at + from) {
        let end = source[at..].find('>').map_or(source.len(), |end| at + end);
        if !source[at..end].contains("alt=") {
            warnings.push(Problem::new(
                Some(line_of(source, at)),
                "An image has no alt text, which people with images off or a screen reader need.",
            ));
        }
        from = end;
    }
    warnings
}

/// The compiled HTML with each placeholder filled in, escaped unless it's trusted HTML.
pub fn fill_html(html: &str, values: &Values) -> String {
    fill(html, |name| Some(values.escaped(name)))
}

/// A subject line with its placeholders filled in, on one line.
pub fn fill_text(text: &str, values: &Values) -> String {
    fill(text, |name| Some(values.plain(name)))
        .replace(['\r', '\n'], " ")
        .trim()
        .to_owned()
}

/// `mrml` reports byte positions ("at position 120:131") and the HTML parser rows ("at 3:22");
/// editors want lines.
fn parse_problem(source: &str, error: &mrml::prelude::parser::Error) -> Problem {
    use mrml::prelude::parser::Error;

    if let Error::EndOfStream { .. } = error {
        return Problem::new(None, "The MJML ends before every element is closed.");
    }
    if let Some(cause) = std::error::Error::source(error) {
        let cause = cause.to_string();
        let (text, rest) = cause.split_once(" at ").unwrap_or((cause.as_str(), ""));
        let line = rest.split(':').next().and_then(|row| row.trim().parse().ok());
        return Problem::new(line, format!("The MJML isn't well-formed: {text}."));
    }
    let message = error.to_string();
    let position = message
        .split_once("at position ")
        .and_then(|(_, rest)| rest.split(':').next())
        .and_then(|start| start.trim().parse::<usize>().ok());
    let text = message.split(" at position ").next().unwrap_or(&message);
    Problem::new(position.map(|at| line_of(source, at)), format!("{text}."))
}

fn line_of(source: &str, at: usize) -> usize {
    let before = &source.as_bytes()[..at.min(source.len())];
    before.iter().filter(|byte| **byte == b'\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE: &str = r#"<mjml><mj-body><mj-section><mj-column>
<mj-text color="{{ style.text }}">Hello {{ name }}</mj-text>
<mj-button href="{{ url }}">Open</mj-button>
</mj-column></mj-section></mj-body></mjml>"#;

    #[test]
    fn email_compiles_mjml_and_keeps_its_placeholders() {
        let style = BTreeMap::from([("text", "#123456".to_owned())]);
        let html = compile(&apply_style(SIMPLE, &style)).unwrap();

        assert!(html.contains("#123456"));
        assert_eq!(variables(&html), ["name", "url"]);
    }

    #[test]
    fn email_fills_values_escaped_and_trusted_html_as_is() {
        let html = compile(&apply_style(SIMPLE, &BTreeMap::new())).unwrap();
        let filled = fill_html(
            &html,
            &Values::new()
                .text("name", "<Ada>")
                .html("url", "https://example.com/?a=1&amp;b=2"),
        );

        assert!(filled.contains("Hello &lt;Ada&gt;"));
        assert!(filled.contains("https://example.com/?a=1&amp;b=2"));
        assert!(!filled.contains("{{"));
    }

    #[test]
    fn email_reports_mjml_errors_by_line() {
        let broken = compile("<mjml>\n<mj-body>\n<mj-section foo=></mj-section></mj-body></mjml>").unwrap_err();
        assert_eq!(broken.line, Some(3));

        let unclosed = compile("<mjml>\n<mj-body>\n<mj-section>").unwrap_err();
        assert_eq!(unclosed.message, "The MJML ends before every element is closed.");
    }

    #[test]
    fn email_refuses_elements_it_would_drop() {
        let problem = compile(
            "<mjml><mj-body>
<mj-section><mj-column><mj-marquee>Hi</mj-marquee></mj-column></mj-section></mj-body></mjml>",
        )
        .unwrap_err();

        assert_eq!(problem.line, Some(2));
        assert!(problem.message.contains("mj-marquee"), "{}", problem.message);
    }

    #[test]
    fn email_refuses_includes() {
        assert!(compile(r#"<mjml><mj-body><mj-include path="/etc/passwd" /></mj-body></mjml>"#).is_err());
    }

    #[test]
    fn email_adds_the_preheader_to_the_head() {
        let html = compile(&with_preheader(SIMPLE, "Read <this>")).unwrap();

        assert!(html.contains("Read &lt;this&gt;"));
    }

    #[test]
    fn email_warns_about_images_without_alt_text() {
        let source = r#"<mjml><mj-body><mj-section><mj-column><mj-image src="https://example.com/a.png" /></mj-column></mj-section></mj-body></mjml>"#;
        let html = compile(source).unwrap();

        assert_eq!(warnings(source, &html).len(), 1);
    }

    #[test]
    fn email_subjects_stay_on_one_line_and_unescaped() {
        let values = Values::from_json(&serde_json::json!({ "user": { "name": "Ada & co\n" } }));

        assert_eq!(fill_text("Hi {{ user.name }}", &values), "Hi Ada & co");
    }

    #[test]
    fn email_ignores_braces_that_are_not_placeholders() {
        assert_eq!(variables("a {{ Not Valid }} b {{x}} {{"), ["x"]);
    }
}
