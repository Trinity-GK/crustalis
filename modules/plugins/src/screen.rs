//! Admin screens and dashboard cards a plugin's code describes as JSON. The admin draws them with
//! its own components (`components/PluginScreen.vue`), so no plugin script runs there: what a
//! plugin sends is read into these types, checked, and anything else is refused.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// A screen or card: a title and sections drawn in order.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PluginScreen")]
pub struct Screen {
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "lowercase")]
#[ts(export, rename = "PluginScreenSection")]
pub enum Section {
    /// A paragraph.
    Text { text: String },
    /// Figures side by side.
    Stats { items: Vec<Stat> },
    /// Rows of text under column headings.
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
        /// Shown instead of an empty table.
        #[serde(default)]
        empty: Option<String>,
    },
    /// Fields posted, as a JSON object of values by key, to `action`.
    Form {
        action: String,
        submit: String,
        fields: Vec<Field>,
    },
    /// Buttons: each posts to its `action`, or opens it with `"method": "get"`.
    Actions { items: Vec<Action> },
    /// A link to another admin page, such as a template in the email module: `href` is a path
    /// under `/admin/`.
    Link {
        label: String,
        href: String,
        #[serde(default)]
        text: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PluginScreenStat")]
pub struct Stat {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PluginScreenField")]
pub struct Field {
    pub key: String,
    pub label: String,
    /// `text`, `long_text`, `number`, `toggle`, `choice`, `date` or `datetime` (`2027-03-01T09:30`,
    /// in the site's time).
    pub kind: String,
    #[serde(default)]
    #[ts(type = "string | number | boolean | null")]
    pub value: Value,
    #[serde(default)]
    pub help: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<Choice>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PluginScreenChoice")]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PluginScreenAction")]
pub struct Action {
    pub label: String,
    /// Another of the plugin's screens: the path after `/screens`.
    pub action: String,
    /// `post` (the default) or `get`.
    #[serde(default)]
    pub method: Option<String>,
    /// Asked before posting, such as "Delete this event?".
    #[serde(default)]
    pub confirm: Option<String>,
    /// `primary`, `neutral` or `error`.
    #[serde(default)]
    pub color: Option<String>,
}

const KINDS: &[&str] = &["text", "long_text", "number", "toggle", "choice", "date", "datetime"];

/// Reads what a plugin sent, refusing anything that isn't a screen the admin can draw. Cards
/// (`form: false`) can't hold forms.
pub fn read(json: &str, form: bool) -> Result<Screen, String> {
    if json.len() > 256 * 1024 {
        return Err("The screen is larger than 256 KB.".into());
    }
    let screen: Screen = serde_json::from_str(json).map_err(|error| format!("The screen can't be read: {error}"))?;
    check(&screen, form)?;
    Ok(screen)
}

fn check(screen: &Screen, form: bool) -> Result<(), String> {
    let short = |text: &str| text.chars().count() <= 200;
    if screen.title.trim().is_empty() || !short(&screen.title) || screen.sections.len() > 30 {
        return Err("A screen needs a title of at most 200 characters and at most 30 sections.".into());
    }
    for section in &screen.sections {
        match section {
            Section::Text { text } if text.chars().count() > 5000 => {
                return Err("Text is limited to 5000 characters.".into());
            }
            Section::Text { .. } => {}
            Section::Stats { items }
                if items.len() > 12 || items.iter().any(|item| !short(&item.label) || !short(&item.value)) =>
            {
                return Err("Stats are limited to 12, with short labels and values.".into());
            }
            Section::Stats { .. } => {}
            Section::Table { columns, rows, .. } => {
                if columns.len() > 12
                    || rows.len() > 500
                    || rows
                        .iter()
                        .any(|row| row.len() > columns.len() || row.iter().any(|cell| cell.chars().count() > 1000))
                {
                    return Err(
                        "Tables are limited to 12 columns and 500 rows, each row no wider than its columns.".into(),
                    );
                }
            }
            Section::Form { .. } if !form => return Err("Cards can't hold forms.".into()),
            Section::Form { action, submit, fields } => {
                path(action)?;
                if !short(submit) || fields.is_empty() || fields.len() > 40 {
                    return Err("A form needs a submit label and 1 to 40 fields.".into());
                }
                for field in fields {
                    let valid = !field.key.is_empty()
                        && field.key.len() <= 60
                        && field.key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                        && short(&field.label)
                        && KINDS.contains(&field.kind.as_str())
                        && (field.kind != "choice" || (1..=100).contains(&field.options.len()))
                        && field.help.as_deref().is_none_or(|help| help.chars().count() <= 500);
                    if !valid {
                        return Err(format!(
                            "Field \"{}\" needs a key of letters, digits and _, a label, and a kind: {}.",
                            field.key,
                            KINDS.join(", ")
                        ));
                    }
                }
            }
            Section::Link { label, href, text } => {
                let (route, query) = href.split_once('?').unwrap_or((href, ""));
                let inside = route.starts_with("/admin/")
                    && !route.contains("//")
                    && !route.contains("..")
                    && route
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_'))
                    && query
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '=' | '&' | '-' | '_' | '.' | '%'));
                if !short(label) || href.len() > 300 || !inside || text.as_deref().is_some_and(|text| !short(text)) {
                    return Err(format!(
                        "Link \"{label}\" needs a label and a path under /admin/, such as /admin/email/templates."
                    ));
                }
            }
            Section::Actions { items } => {
                if items.len() > 10 {
                    return Err("At most 10 buttons in a row.".into());
                }
                for item in items {
                    path(&item.action)?;
                    let method_ok = item
                        .method
                        .as_deref()
                        .is_none_or(|method| matches!(method, "get" | "post"));
                    let color_ok = item
                        .color
                        .as_deref()
                        .is_none_or(|color| matches!(color, "primary" | "neutral" | "error"));
                    if !short(&item.label) || !method_ok || !color_ok {
                        return Err(format!(
                            "Button \"{}\" needs a label, get or post, and primary, neutral or error.",
                            item.label
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

/// A path within the plugin's screens: empty, or `/` followed by letters, digits, `-`, `_` and
/// `/`, and an optional query.
pub fn path(path: &str) -> Result<(), String> {
    let (route, query) = path.split_once('?').unwrap_or((path, ""));
    let valid = path.len() <= 300
        && (route.is_empty()
            || route.starts_with('/')
                && !route.contains("//")
                && route
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_')))
        && query
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '=' | '&' | '-' | '_' | '.' | '%'));
    if valid {
        Ok(())
    } else {
        Err(format!(
            "\"{path}\" isn't a path within the plugin's screens, such as /events or /events?page=2."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screens_are_read_and_checked() {
        let screen = read(
            r#"{"title":"Events","sections":[{"type":"text","text":"Hi"},{"type":"actions","items":[{"label":"Delete","action":"/events/1/delete","confirm":"Sure?","color":"error"}]}]}"#,
            true,
        )
        .unwrap();
        assert_eq!(screen.sections.len(), 2);

        assert!(read(r#"{"title":"x","sections":[{"type":"script","src":"a.js"}]}"#, true).is_err());
        assert!(read(r#"{"title":"x","html":"<b>"}"#, true).is_err());
        assert!(
            read(
                r#"{"title":"x","sections":[{"type":"link","label":"Templates","href":"/admin/email/templates"}]}"#,
                false
            )
            .is_ok()
        );
        for href in [
            "https://evil.example",
            "/admin//evil",
            "/pages/a",
            "/admin/../logout",
            "javascript:alert(1)",
        ] {
            let json = format!(r#"{{"title":"x","sections":[{{"type":"link","label":"Go","href":"{href}"}}]}}"#);
            assert!(read(&json, false).is_err(), "{href}");
        }
        assert!(read(r#"{"title":"x","sections":[{"type":"actions","items":[{"label":"Go","action":"https://evil.example"}]}]}"#, true).is_err());
        assert!(
            read(
                r#"{"title":"x","sections":[{"type":"actions","items":[{"label":"Go","action":"//evil.example"}]}]}"#,
                true
            )
            .is_err()
        );
        assert!(
            read(
                r#"{"title":"x","sections":[{"type":"form","action":"","submit":"Save","fields":[{"key":"a","label":"A","kind":"text"}]}]}"#,
                false
            )
            .is_err()
        );
    }
}
