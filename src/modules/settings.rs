//! Settings a module adds: declared with [`Module::settings`](super::Module::settings), edited by
//! staff with `settings.manage` under Admin → Settings, and stored in the `settings` table as
//! `<module>.<key>`. A module reads them with [`of`]:
//!
//! ```ignore
//! let settings = crate::modules::settings::of("reviews").await?;
//! let per_page = settings.number("per_page");
//! ```

use std::collections::BTreeMap;
use std::sync::Arc;

use laravel::db;
use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::support::i18n;

/// One setting: what staff see on the form, what it accepts, and its value until someone saves one.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    pub key: &'static str,
    pub label: &'static str,
    pub help: Option<&'static str>,
    pub kind: Kind,
    /// Stored form of the default: text as is, `"1"`/`"0"` for toggles, digits for numbers.
    pub default: &'static str,
    /// Whether it says where the module's secrets are sent; see [`Setting::destination`].
    pub destination: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    /// One line, up to `max` characters.
    Text {
        max: usize,
    },
    /// Several lines, up to `max` characters.
    LongText {
        max: usize,
    },
    Toggle,
    /// A whole number from `min` to `max`.
    Number {
        min: i64,
        max: i64,
    },
    /// One of `(value, label)`.
    Choice {
        options: &'static [(&'static str, &'static str)],
    },
    /// One of the `(value, label)` pairs `options` returns when asked, for lists that depend on the
    /// build or the database. Labels are shown as they are, so translate them in `options`. The
    /// default is always accepted, so the form saves before the list has anything in it.
    ChoiceFrom {
        options: fn() -> Vec<(String, String)>,
    },
    /// A key or password: stored encrypted with `APP_KEY`, never sent back to the browser (the form
    /// only learns whether one is saved), and kept when the field is left blank. Module settings only.
    Secret,
}

impl Setting {
    const fn new(key: &'static str, label: &'static str, kind: Kind, default: &'static str) -> Self {
        Self {
            key,
            label,
            help: None,
            kind,
            default,
            destination: false,
        }
    }

    /// One line of text, up to 255 characters.
    pub const fn text(key: &'static str, label: &'static str) -> Self {
        Self::new(key, label, Kind::Text { max: 255 }, "")
    }

    /// Several lines of text, up to 5,000 characters.
    pub const fn long_text(key: &'static str, label: &'static str) -> Self {
        Self::new(key, label, Kind::LongText { max: 5000 }, "")
    }

    /// On or off; off by default.
    pub const fn toggle(key: &'static str, label: &'static str) -> Self {
        Self::new(key, label, Kind::Toggle, "0")
    }

    /// A whole number from `min` to `max`; `min` by default.
    pub const fn number(key: &'static str, label: &'static str, min: i64, max: i64, default: &'static str) -> Self {
        Self::new(key, label, Kind::Number { min, max }, default)
    }

    /// One of `options` as `(value, label)`; the first by default.
    pub const fn choice(
        key: &'static str,
        label: &'static str,
        options: &'static [(&'static str, &'static str)],
    ) -> Self {
        let default = match options.first() {
            Some((value, _)) => value,
            None => "",
        };
        Self::new(key, label, Kind::Choice { options }, default)
    }

    /// One of what `options` returns when the form is drawn or saved; `default` until someone chooses.
    pub const fn choice_from(
        key: &'static str,
        label: &'static str,
        options: fn() -> Vec<(String, String)>,
        default: &'static str,
    ) -> Self {
        Self::new(key, label, Kind::ChoiceFrom { options }, default)
    }

    /// A key or password, stored encrypted; read it with [`ModuleSettings::secret`].
    pub const fn secret(key: &'static str, label: &'static str) -> Self {
        Self::new(key, label, Kind::Secret, "")
    }

    pub const fn default(self, value: &'static str) -> Self {
        Self { default: value, ..self }
    }

    /// Says where the module's secrets are sent (an address, a provider). When it changes, a saved
    /// secret has to be entered again or removed, so whoever changes it isn't sent the old one.
    pub const fn destination(self) -> Self {
        Self {
            destination: true,
            ..self
        }
    }

    /// A line of help under the field.
    pub const fn help(self, text: &'static str) -> Self {
        Self {
            help: Some(text),
            ..self
        }
    }

    /// Whether what staff sent leaves the stored value as it is: a secret field left blank (or sent
    /// back as `true`, meaning "one is saved").
    pub fn keeps(&self, value: &Value) -> bool {
        matches!(self.kind, Kind::Secret)
            && match value {
                Value::Null | Value::Bool(true) => true,
                Value::String(text) => text.trim().is_empty(),
                _ => false,
            }
    }

    /// The stored value for what staff sent, or the message to show them. A secret is encrypted
    /// here, and `false` removes it.
    pub fn accept(&self, value: &Value) -> Result<String, &'static str> {
        match self.kind {
            Kind::Secret => match value {
                Value::Bool(false) => Ok(String::new()),
                Value::String(text) if !text.trim().is_empty() && text.len() <= 4096 => {
                    laravel::crypt::encrypt_string(text.trim()).map_err(|_| "This couldn’t be saved. Is APP_KEY set?")
                }
                _ => Err("Enter the key."),
            },
            Kind::Text { max } | Kind::LongText { max } => {
                let text = match value {
                    Value::Null => "",
                    Value::String(text) => text.trim(),
                    _ => return Err("Enter text."),
                };
                if text.chars().count() > max {
                    return Err("This is too long.");
                }
                Ok(text.to_owned())
            }
            Kind::Toggle => match value {
                Value::Bool(on) => Ok(if *on { "1" } else { "0" }.to_owned()),
                _ => Err("Choose on or off."),
            },
            Kind::Number { min, max } => match value.as_i64() {
                Some(number) if (min..=max).contains(&number) => Ok(number.to_string()),
                _ => Err("Choose a whole number in the allowed range."),
            },
            Kind::Choice { options } => match value.as_str() {
                Some(chosen) if options.iter().any(|(option, _)| *option == chosen) => Ok(chosen.to_owned()),
                _ => Err("Choose one of the options."),
            },
            Kind::ChoiceFrom { options } => match value.as_str() {
                Some(chosen) if chosen == self.default || options().iter().any(|(option, _)| option == chosen) => {
                    Ok(chosen.to_owned())
                }
                _ => Err("Choose one of the options."),
            },
        }
    }

    /// The stored value as JSON for the form: a string, a boolean or a number.
    pub fn json(&self, stored: &str) -> Value {
        match self.kind {
            Kind::Toggle => Value::Bool(stored == "1"),
            Kind::Secret => Value::Bool(!stored.is_empty()),
            Kind::Number { .. } => stored.parse::<i64>().map(Value::from).unwrap_or(Value::Null),
            _ => Value::String(stored.to_owned()),
        }
    }

    /// What the admin form needs to draw the field, in the viewer's language.
    pub fn field(&self) -> SettingField {
        let (kind, min, max) = match self.kind {
            Kind::Text { max } => ("text", None, Some(max as i64)),
            Kind::LongText { max } => ("longText", None, Some(max as i64)),
            Kind::Toggle => ("toggle", None, None),
            Kind::Number { min, max } => ("number", Some(min), Some(max)),
            Kind::Choice { .. } | Kind::ChoiceFrom { .. } => ("choice", None, None),
            Kind::Secret => ("secret", None, None),
        };
        let options = match self.kind {
            Kind::Choice { options } => options
                .iter()
                .map(|(value, label)| SettingOption {
                    value: (*value).to_owned(),
                    label: i18n::trans(label),
                })
                .collect(),
            Kind::ChoiceFrom { options } => options()
                .into_iter()
                .map(|(value, label)| SettingOption { value, label })
                .collect(),
            _ => Vec::new(),
        };

        SettingField {
            key: self.key.to_owned(),
            label: i18n::trans(self.label),
            help: self.help.map(i18n::trans),
            kind: kind.to_owned(),
            min,
            max,
            options,
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SettingField {
    pub key: String,
    pub label: String,
    pub help: Option<String>,
    /// `text`, `longText`, `toggle`, `number`, `choice` or `secret` (whose value is only whether one is
    /// saved).
    pub kind: String,
    #[ts(type = "number | null")]
    pub min: Option<i64>,
    #[ts(type = "number | null")]
    pub max: Option<i64>,
    pub options: Vec<SettingOption>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SettingOption {
    pub value: String,
    pub label: String,
}

/// A module's settings as saved, with defaults for the rest.
#[derive(Debug, Clone)]
pub struct ModuleSettings {
    declared: &'static [Setting],
    values: BTreeMap<&'static str, String>,
}

impl ModuleSettings {
    /// `declared` with their defaults, then each stored value that is still valid.
    pub fn new<'a>(declared: &'static [Setting], stored: impl IntoIterator<Item = (&'a str, String)>) -> Self {
        let mut values: BTreeMap<&'static str, String> = declared
            .iter()
            .map(|setting| (setting.key, setting.default.to_owned()))
            .collect();
        for (key, value) in stored {
            let Some(setting) = declared.iter().find(|setting| setting.key == key) else {
                continue;
            };
            // A value saved under older rules (a narrowed range, a removed option) falls back to the
            // default. A secret is checked when it's read.
            if matches!(setting.kind, Kind::Secret) || setting.accept(&setting.json(&value)).is_ok() {
                values.insert(setting.key, value);
            }
        }
        Self { declared, values }
    }

    /// The stored form of any setting, a secret still encrypted.
    pub fn stored(&self, key: &str) -> &str {
        self.raw(key)
    }

    /// The value of a text or choice setting.
    pub fn text(&self, key: &str) -> &str {
        self.raw(key)
    }

    pub fn toggle(&self, key: &str) -> bool {
        self.raw(key) == "1"
    }

    pub fn number(&self, key: &str) -> i64 {
        self.raw(key).parse().unwrap_or_default()
    }

    /// A secret setting's value, or `None` when none is saved or it can't be read (`APP_KEY`
    /// changed since it was saved).
    pub fn secret(&self, key: &str) -> Option<String> {
        let stored = self.raw(key);
        if stored.is_empty() {
            return None;
        }
        laravel::crypt::decrypt_string(stored)
            .inspect_err(|_| tracing::warn!(key, "a module secret couldn't be decrypted; was APP_KEY changed?"))
            .ok()
    }

    fn raw(&self, key: &str) -> &str {
        let value = self.values.get(key);
        debug_assert!(value.is_some(), "no module setting `{key}` is declared");
        value.map_or("", String::as_str)
    }

    /// Every value as JSON, by key, for the admin form.
    pub fn json(&self) -> Map<String, Value> {
        self.declared
            .iter()
            .map(|setting| (setting.key.to_owned(), setting.json(self.raw(setting.key))))
            .collect()
    }
}

#[derive(db::FromRow)]
struct Row {
    key: String,
    value: String,
}

/// The settings of the installed module called `module`, read once per request. A module without
/// settings has none, and every key reads as empty.
#[laravel::once]
pub async fn of(module: String) -> laravel::Result<Arc<ModuleSettings>> {
    let declared = super::with_settings(&module).map_or(&[][..], |module| module.settings());

    let prefix = format!("{module}.");
    let rows: Vec<Row> = crate::support::settings::on_site()
        // `_` in a module name matches any character here; the prefix check below is exact.
        .filter(db::col("key").like(format!("{prefix}%")))
        .get()
        .await?;
    let stored = rows
        .iter()
        .filter_map(|row| Some((row.key.strip_prefix(&prefix)?, row.value.clone())));

    Ok(Arc::new(ModuleSettings::new(declared, stored)))
}

/// Saves `values` (already accepted) for `module`.
pub async fn save(module: &str, values: &BTreeMap<&'static str, String>) -> laravel::Result<()> {
    for (key, value) in values {
        crate::support::settings::put(&format!("{module}.{key}"), value).await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn module_3_settings_accept_only_what_they_declare() {
        let title = Setting::text("title", "Title");
        assert_eq!(title.accept(&json!("  Hi  ")), Ok("Hi".to_owned()));
        assert_eq!(title.accept(&Value::Null), Ok(String::new()));
        assert!(title.accept(&json!("x".repeat(256))).is_err());
        assert!(title.accept(&json!(7)).is_err());

        let on = Setting::toggle("on", "On");
        assert_eq!(on.accept(&json!(true)), Ok("1".to_owned()));
        assert!(on.accept(&json!("yes")).is_err());

        let count = Setting::number("count", "Count", 1, 10, "3");
        assert_eq!(count.accept(&json!(10)), Ok("10".to_owned()));
        assert!(count.accept(&json!(11)).is_err());
        assert!(count.accept(&json!(2.5)).is_err());

        let size = Setting::choice("size", "Size", &[("s", "Small"), ("l", "Large")]);
        assert_eq!(size.default, "s");
        assert_eq!(size.accept(&json!("l")), Ok("l".to_owned()));
        assert!(size.accept(&json!("xl")).is_err());

        fn colours() -> Vec<(String, String)> {
            vec![("red".to_owned(), "Red".to_owned())]
        }
        let colour = Setting::choice_from("colour", "Colour", colours, "blue");
        assert_eq!(colour.accept(&json!("red")), Ok("red".to_owned()));
        assert_eq!(
            colour.accept(&json!("blue")),
            Ok("blue".to_owned()),
            "the default, though not listed"
        );
        assert!(colour.accept(&json!("green")).is_err());
    }
}
