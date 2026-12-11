//! Block templates: HTML with `{{ field }}` and `{{ settings.key }}` filled in (always escaped), `{{#field}}…{{/field}}` kept only when the field has a value and
//! `{{^field}}…{{/field}}` only when it hasn't. Nothing else: no loops, no raw output, no includes,
//! so a template can't run code or break out of the page. The page sanitizer still cleans the result.

/// Values a template reads.
pub trait Values {
    fn get(&self, name: &str) -> Option<String>;
}

#[derive(Debug, PartialEq)]
enum Part<'a> {
    Text(&'a str),
    Value(&'a str),
    Section {
        name: &'a str,
        inverted: bool,
        parts: Vec<Part<'a>>,
    },
}

const MAX_DEPTH: usize = 4;

/// Whether `template` is one this module can fill in, or what's wrong with it.
pub fn check(template: &str) -> Result<(), String> {
    parse(template).map(|_| ())
}

/// `template` filled in from `values`.
pub fn render(template: &str, values: &dyn Values) -> String {
    let mut html = String::with_capacity(template.len());
    if let Ok(parts) = parse(template) {
        write(&parts, values, &mut html);
    }
    html
}

fn write(parts: &[Part<'_>], values: &dyn Values, html: &mut String) {
    for part in parts {
        match part {
            Part::Text(text) => html.push_str(text),
            Part::Value(name) => html.push_str(&escape(&values.get(name).unwrap_or_default())),
            Part::Section { name, inverted, parts } => {
                let present = values.get(name).is_some_and(|value| !value.is_empty() && value != "0");
                if present != *inverted {
                    write(parts, values, html);
                }
            }
        }
    }
}

fn parse(template: &str) -> Result<Vec<Part<'_>>, String> {
    let mut rest = template;
    let (parts, closed) = parse_until(&mut rest, None, 0)?;
    debug_assert!(closed.is_none());
    Ok(parts)
}

fn parse_until<'a>(
    rest: &mut &'a str,
    open: Option<&'a str>,
    depth: usize,
) -> Result<(Vec<Part<'a>>, Option<&'a str>), String> {
    let mut parts = Vec::new();
    loop {
        let Some(start) = rest.find("{{") else {
            if !rest.is_empty() {
                parts.push(Part::Text(rest));
            }
            *rest = "";
            return match open {
                Some(name) => Err(format!("{{{{#{name}}}}} is never closed.")),
                None => Ok((parts, None)),
            };
        };
        if start > 0 {
            parts.push(Part::Text(&rest[..start]));
        }
        let after = &rest[start + 2..];
        let end = after.find("}}").ok_or("A {{ has no closing }}.")?;
        let tag = after[..end].trim();
        *rest = &after[end + 2..];

        if let Some(name) = tag.strip_prefix('/') {
            let name = name.trim();
            return match open {
                Some(open) if open == name => Ok((parts, Some(name))),
                _ => Err(format!("{{{{/{name}}}}} closes nothing.")),
            };
        }
        if let Some((inverted, name)) = tag
            .strip_prefix('#')
            .map(|name| (false, name))
            .or_else(|| tag.strip_prefix('^').map(|name| (true, name)))
        {
            let name = name.trim();
            if !is_name(name) {
                return Err(format!("\"{name}\" isn't a field or settings.<key>."));
            }
            if depth + 1 > MAX_DEPTH {
                return Err("Sections are nested too deeply.".into());
            }
            let (inner, _) = parse_until(rest, Some(name), depth + 1)?;
            parts.push(Part::Section {
                name,
                inverted,
                parts: inner,
            });
            continue;
        }
        if !is_name(tag) {
            return Err(format!("\"{tag}\" isn't a field or settings.<key>."));
        }
        parts.push(Part::Value(tag));
    }
}

fn is_name(name: &str) -> bool {
    let simple = |part: &str| {
        !part.is_empty() && part.len() <= 40 && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    match name.split_once('.') {
        Some(("settings", key)) => simple(key),
        Some(_) => false,
        None => simple(name),
    }
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            '{' => escaped.push_str("&#123;"),
            _ => escaped.push(c),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    struct Map(HashMap<&'static str, &'static str>);

    impl Values for Map {
        fn get(&self, name: &str) -> Option<String> {
            self.0.get(name).map(|value| (*value).to_owned())
        }
    }

    #[test]
    fn fills_in_escaped_values_and_sections() {
        let values = Map(HashMap::from([("title", "<b>Hi</b>"), ("settings.colour", "red\"x")]));
        let html = render(
            r#"<h2 data-c="{{ settings.colour }}">{{ title }}</h2>{{#text}}<p>{{text}}</p>{{/text}}{{^text}}<p>Nothing</p>{{/text}}"#,
            &values,
        );
        assert_eq!(
            html,
            r#"<h2 data-c="red&quot;x">&lt;b&gt;Hi&lt;/b&gt;</h2><p>Nothing</p>"#
        );
    }

    #[test]
    fn refuses_what_it_cant_fill_in() {
        for template in [
            "{{ title",
            "{{#a}}open",
            "{{/a}}",
            "{{ a.b }}",
            "{{ t Hello }}",
            "{{{ raw }}}",
            "{{> partial }}",
            "{{#a}}{{#b}}{{#c}}{{#d}}{{#e}}x{{/e}}{{/d}}{{/c}}{{/b}}{{/a}}",
        ] {
            assert!(check(template).is_err(), "{template}");
        }
    }
}
