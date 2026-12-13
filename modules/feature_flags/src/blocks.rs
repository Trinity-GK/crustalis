//! The `flag` and `experiment` blocks. Each starts with a `key:` line; the rest is Markdown, and in
//! an experiment a line of `---` starts each next version:
//!
//! ````markdown
//! ```experiment
//! key: hero
//! ---
//! ## Book a table tonight
//! ---
//! ## Dinner is waiting
//! ```
//! ````
//!
//! Pages are built once for everyone, so each block holds all its versions and the module's script
//! on the site picks: until it does (and for visitors who don't count), a flag's content is hidden
//! and an experiment shows its first version (resources/css/site.css).

use cms_module_pages::support::markdown::to_safe_html;

/// The key, and the versions as Markdown (one for a flag).
pub fn parse(source: &str) -> Option<(String, Vec<String>)> {
    let mut lines = source.lines().skip_while(|line| line.trim().is_empty());
    let key = lines.next()?.trim().strip_prefix("key:")?.trim().to_owned();
    let valid = !key.is_empty()
        && key.len() <= 64
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !valid {
        return None;
    }

    let mut versions = vec![String::new()];
    for line in lines {
        if line.trim() == "---" {
            versions.push(String::new());
        } else {
            let version = versions.last_mut().expect("one version at least");
            version.push_str(line);
            version.push('\n');
        }
    }
    versions.retain(|version| !version.trim().is_empty());

    Some((key, versions))
}

pub fn flag(source: &str) -> String {
    let Some((key, versions)) = parse(source) else {
        return String::new();
    };
    format!(
        r#"<div class="feature_flags-flag" data-feature_flags-key="{key}">{}</div>"#,
        to_safe_html(&versions.join("\n"))
    )
}

pub fn experiment(source: &str) -> String {
    let Some((key, versions)) = parse(source) else {
        return String::new();
    };
    let versions: String = versions
        .iter()
        .map(|version| format!(r#"<div class="feature_flags-version">{}</div>"#, to_safe_html(version)))
        .collect();

    format!(r#"<div class="feature_flags-experiment" data-feature_flags-key="{key}">{versions}</div>"#)
}

/// `body` with each `experiment` block for `key` replaced by its version `winner`, or `None` when
/// there's no such block.
pub fn keep(body: &str, key: &str, winner: usize) -> Option<String> {
    let lines: Vec<&str> = body.split_inclusive('\n').collect();
    let mut out = String::with_capacity(body.len());
    let mut changed = false;
    let mut i = 0;

    while i < lines.len() {
        let close = opening(lines[i]).and_then(|fence| (i + 1..lines.len()).find(|&j| closes(lines[j], &fence)));
        let Some(close) = close else {
            out.push_str(lines[i]);
            i += 1;
            continue;
        };
        match parse(&lines[i + 1..close].concat()) {
            Some((found, versions)) if found == key && winner < versions.len() => {
                out.push_str(versions[winner].trim_end());
                out.push('\n');
                changed = true;
            }
            _ => out.push_str(&lines[i..=close].concat()),
        }
        i = close + 1;
    }

    changed.then_some(out)
}

/// The fence a line opens an `experiment` block with.
fn opening(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let mark = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let fence: String = trimmed.chars().take_while(|c| *c == mark).collect();
    let indented = line.len() - trimmed.len() >= 4;

    (fence.len() >= 3 && !indented && trimmed[fence.len()..].trim() == "experiment").then_some(fence)
}

fn closes(line: &str, fence: &str) -> bool {
    let line = line.trim();
    line.len() >= fence.len() && line.chars().all(|c| fence.starts_with(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str =
        "Intro\n\n```experiment\nkey: hero\n---\n## Book a table\n---\n## Dinner is waiting\n```\n\nAfter\n";

    #[test]
    fn an_experiment_holds_every_version_and_a_flag_its_content() {
        let html = experiment("key: hero\n---\n**A**\n---\n**B**\n");
        assert!(
            html.starts_with(r#"<div class="feature_flags-experiment" data-feature_flags-key="hero">"#),
            "{html}"
        );
        assert_eq!(
            html.matches(r#"<div class="feature_flags-version">"#).count(),
            2,
            "{html}"
        );
        assert!(html.contains("<strong>B</strong>"), "{html}");

        let html = flag("key: new-pricing\nOur **new** prices");
        assert!(
            html.contains(r#"data-feature_flags-key="new-pricing""#) && html.contains("<strong>new</strong>"),
            "{html}"
        );
        assert_eq!(flag("key: Bad Key\nx"), "");
        assert_eq!(experiment("no key"), "");
    }

    #[test]
    fn keeping_a_version_replaces_the_block_with_it() {
        let kept = keep(PAGE, "hero", 1).unwrap();
        assert_eq!(kept, "Intro\n\n## Dinner is waiting\n\nAfter\n");
        assert_eq!(keep(PAGE, "other", 0), None);
        assert_eq!(keep(PAGE, "hero", 5), None);
        let long = "````experiment\nkey: hero\n---\nA\n---\n```hero\ntitle: B\n```\n````\n";
        assert_eq!(keep(long, "hero", 1).unwrap(), "```hero\ntitle: B\n```\n");
    }
}
