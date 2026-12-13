//! The checks on a page's HTML as the site renders it: alt text, links and buttons without a name,
//! heading levels, form fields without a label. The page's title is its h1, drawn by the layout, so
//! the body's headings start below it.

use scraper::{ElementRef, Html, Selector};

pub const ERROR: &str = "error";
pub const WARNING: &str = "warning";

/// One problem: which rule found it, how bad it is, and what's wrong and how to fix it, in English
/// with `:name` placeholders filled from `params` when shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub rule: &'static str,
    pub severity: &'static str,
    pub message: &'static str,
    pub hint: &'static str,
    pub params: Vec<(&'static str, String)>,
}

impl Problem {
    fn error(rule: &'static str, message: &'static str, hint: &'static str) -> Self {
        Self {
            rule,
            severity: ERROR,
            message,
            hint,
            params: Vec::new(),
        }
    }

    fn warning(rule: &'static str, message: &'static str, hint: &'static str) -> Self {
        Self {
            severity: WARNING,
            ..Self::error(rule, message, hint)
        }
    }

    fn with(mut self, name: &'static str, value: impl ToString) -> Self {
        self.params.push((name, value.to_string()));
        self
    }
}

/// Every rule, on a page body's HTML.
pub fn check(html: &str) -> Vec<Problem> {
    let html = Html::parse_fragment(html);
    [images, links, buttons, headings, fields]
        .iter()
        .flat_map(|rule| rule(&html))
        .collect()
}

/// Whether the site's page template names the page's language (`<html lang="…">`), so screen
/// readers pronounce it right.
pub fn declares_language(template: &str) -> bool {
    let Some(start) = template.find("<html") else {
        return false;
    };
    let tag = &template[start..template[start..].find('>').map_or(template.len(), |end| start + end)];
    tag.split_whitespace().any(|attribute| {
        attribute
            .strip_prefix("lang=")
            .is_some_and(|value| !value.trim_matches(['"', '\'']).trim().is_empty())
    })
}

fn select<'a>(html: &'a Html, selector: &str) -> Vec<ElementRef<'a>> {
    html.select(&Selector::parse(selector).expect("a valid selector"))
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

fn attribute<'a>(element: &ElementRef<'a>, name: &str) -> Option<&'a str> {
    element.attr(name).map(str::trim).filter(|value| !value.is_empty())
}

/// What a screen reader announces for a link or button: its text, an image's alt text in it, or
/// its `aria-label` or `title`.
fn has_name(element: &ElementRef<'_>) -> bool {
    !text_of(element).is_empty()
        || attribute(element, "aria-label").is_some()
        || attribute(element, "aria-labelledby").is_some()
        || attribute(element, "title").is_some()
        || element
            .select(&Selector::parse("img").expect("a valid selector"))
            .any(|image| attribute(&image, "alt").is_some())
}

fn images(html: &Html) -> Vec<Problem> {
    select(html, "img")
        .iter()
        .filter(|image| attribute(image, "alt").is_none() && image.attr("role") != Some("presentation"))
        .map(|image| {
            Problem::error(
                "image-alt",
                "An image has no alt text: :src",
                "Describe what it shows in the brackets: ![What it shows](…). Screen readers read it out.",
            )
            .with("src", image.attr("src").unwrap_or_default())
        })
        .collect()
}

fn links(html: &Html) -> Vec<Problem> {
    select(html, "a[href]")
        .iter()
        .filter(|link| !has_name(link))
        .map(|link| {
            Problem::error(
                "link-empty",
                "A link has no text: :href",
                "Write where it leads in the brackets: [Opening hours](:href). Screen readers announce links by their text.",
            )
            .with("href", link.attr("href").unwrap_or_default())
        })
        .collect()
}

fn buttons(html: &Html) -> Vec<Problem> {
    select(html, "button, [role=button], input[type=button], input[type=submit]")
        .iter()
        .filter(|button| !has_name(button) && attribute(button, "value").is_none())
        .map(|_| {
            Problem::error(
                "button-empty",
                "A button has no text",
                "Give the button words, or an aria-label, so it can be told apart.",
            )
        })
        .collect()
}

fn headings(html: &Html) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut previous = 1;
    for heading in select(html, "h1, h2, h3, h4, h5, h6") {
        let level: usize = heading.value().name()[1..].parse().unwrap_or(2);
        let text = text_of(&heading);
        if level == 1 {
            problems.push(
                Problem::warning(
                    "heading-h1",
                    "A second h1: “:text”",
                    "The title is the page’s h1. Start the body’s headings at ## (h2).",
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

fn fields(html: &Html) -> Vec<Problem> {
    let labelled_ids: Vec<&str> = select(html, "label[for]")
        .iter()
        .filter_map(|label| label.attr("for"))
        .collect();
    select(html, "input, select, textarea")
        .iter()
        .filter(|field| {
            !matches!(
                field.attr("type").unwrap_or("text"),
                "hidden" | "submit" | "button" | "reset" | "image"
            )
        })
        .filter(|field| {
            let in_label = field
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|parent| parent.value().name() == "label");
            let for_label = attribute(field, "id").is_some_and(|id| labelled_ids.contains(&id));
            !(in_label
                || for_label
                || attribute(field, "aria-label").is_some()
                || attribute(field, "aria-labelledby").is_some()
                || attribute(field, "title").is_some())
        })
        .map(|field| {
            Problem::error(
                "field-label",
                "A form field has no label: :name",
                "Put a <label> before it with a for matching its id, or wrap it in one.",
            )
            .with(
                "name",
                field.attr("name").or(field.attr("id")).unwrap_or(field.value().name()),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(html: &str) -> Vec<&'static str> {
        check(html).iter().map(|problem| problem.rule).collect()
    }

    #[test]
    fn images_need_alt_text_unless_marked_as_decoration() {
        assert_eq!(
            rules(r#"<img src="a.jpg"><img src="b.jpg" alt=""><img src="c.jpg" alt="A cat">"#),
            ["image-alt", "image-alt"]
        );
        assert!(rules(r#"<img src="d.jpg" alt="" role="presentation">"#).is_empty());
    }

    #[test]
    fn links_and_buttons_need_a_name() {
        assert_eq!(
            rules(r#"<a href="/x"></a><a href="/y"> </a>"#),
            ["link-empty", "link-empty"]
        );
        assert!(rules(r#"<a href="/x">Prices</a><a href="/y"><img src="i.png" alt="Home"></a><a href="/z" aria-label="Close"></a>"#).is_empty());
        assert_eq!(
            rules(r#"<button></button><button>Send</button><input type="submit">"#),
            ["button-empty", "button-empty"]
        );
    }

    #[test]
    fn headings_go_down_one_level_at_a_time() {
        assert_eq!(
            rules("<h2>A</h2><h4>B</h4><h1>C</h1><h2>D</h2>"),
            ["heading-skip", "heading-h1"]
        );
        assert!(rules("<h2>A</h2><h3>B</h3><h2>C</h2><h3>D</h3><h4>E</h4>").is_empty());
    }

    #[test]
    fn form_fields_need_a_label() {
        let html = r#"<label for="a">Name</label><input id="a"><label>Email <input name="email"></label>
            <input name="phone"><input type="hidden" name="t"><textarea aria-label="Message"></textarea><select name="size"></select>"#;
        let found = check(html);
        assert_eq!(
            found.iter().map(|problem| problem.rule).collect::<Vec<_>>(),
            ["field-label", "field-label"]
        );
        assert_eq!(found[0].params, [("name", "phone".to_owned())]);
    }

    #[test]
    fn the_template_must_name_the_language() {
        assert!(declares_language(
            r#"<!doctype html><html lang="{{ page.props.locale }}"><head>"#
        ));
        assert!(!declares_language("<!doctype html><html><head>"));
        assert!(!declares_language(r#"<html lang="">"#));
        assert!(declares_language(include_str!("../../../resources/views/site.html")));
    }
}
