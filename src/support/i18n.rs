//! Translations. Each locale has a folder in `resources/lang` with three catalogs, all keyed by the
//! English text so a missing entry falls back to readable English:
//!
//! - `site.json` and `admin.json`: the interface strings each frontend bundle receives as props.
//! - `server.json`: messages the server writes (`messages`) and field names (`attributes`). Its
//!   `messages` also hold the framework's validation templates, like
//!   `"The :attribute field is required."`, so a rendered validation message is matched back to its
//!   template and translated with its values, including the field name.
//!
//! The request's locale is the language its address names when a module says so
//! (`use_address_language`), then the visitor's choice (session), then their saved preference,
//! then `Accept-Language`, then `APP_LOCALE`.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use laravel::axum::body::{Body, to_bytes};
use laravel::config::Section;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::models::User;

pub const SESSION_KEY: &str = "locale";

/// Session keys that carry messages to the next page: validation errors (the framework's and
/// Inertia's), `status` and `notice` messages, and Inertia flash data, whose `toast` is a message.
const FLASHED_ERRORS: [&str; 2] = ["errors", "inertia.errors"];
const FLASHED_MESSAGES: [&str; 2] = ["status", "notice"];
const FLASHED_DATA: &str = "inertia.flash_data";

const MAX_ERROR_BODY: usize = 1024 * 1024;

#[derive(Debug, Clone, Section)]
pub struct LocaleConfig {
    #[env("APP_LOCALES", separator = ",")]
    pub locales: Vec<String>,

    #[env("APP_LOCALE", default = "en")]
    pub default: String,
}

/// Which site's languages the request is on: set by `sites::resolve_site` from the site's row.
pub const SITE_LANGUAGES: &str = "site_languages";

/// The current site's languages: the app's (`APP_LOCALES`, `APP_LOCALE`) narrowed to those the
/// site lists, with the site's own default language if it has one. Sites that list none, and code
/// outside a request, get the app's.
pub fn locales() -> LocaleConfig {
    let app = laravel::config().section::<LocaleConfig>().clone();
    let Some((listed, default)) = laravel::context::get_hidden::<(Vec<String>, Option<String>)>(SITE_LANGUAGES) else {
        return app;
    };
    let supported = app.supported();
    let locales: Vec<String> = listed.into_iter().filter(|locale| supported.contains(locale)).collect();
    if locales.is_empty() {
        return app;
    }

    LocaleConfig {
        default: default.unwrap_or(app.default),
        locales,
    }
}

impl LocaleConfig {
    pub fn supported(&self) -> Vec<String> {
        let mut locales: Vec<String> = self
            .locales
            .iter()
            .map(|l| l.trim().to_lowercase())
            .filter(|l| !l.is_empty())
            .collect();

        if locales.is_empty() {
            locales = vec!["en".to_owned(), "ja".to_owned()];
        }

        locales
    }

    /// The language page content is written in first; other languages are translations of it.
    pub fn content_default(&self) -> String {
        let supported = self.supported();
        let default = self.default.trim().to_lowercase();

        if supported.contains(&default) {
            default
        } else {
            supported[0].clone()
        }
    }

    pub fn is_supported(&self, locale: &str) -> bool {
        self.supported().iter().any(|supported| supported == locale)
    }
}

/// Which frontend bundle a page belongs to, so each receives only its own strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bundle {
    Site,
    Admin,
}

const ADDRESS_LOCALE: &str = "address_locale";

/// The language the request's address names (`/ja/pages/about`), for this request only: it wins
/// over the visitor's choice, so a page's interface matches its text. Called by module web
/// middleware, which runs before `set_locale`; an unsupported language is ignored.
pub fn use_address_language(locale: &str) {
    laravel::context::add_hidden(ADDRESS_LOCALE, locale.to_owned());
}

#[middleware]
pub async fn set_locale(session: Session, request: Request, next: Next) -> Response {
    let config = locales();
    let supported = config.supported();

    let mut locale = laravel::context::get_hidden::<String>(ADDRESS_LOCALE)
        .filter(|locale| supported.contains(locale))
        .or_else(|| {
            session
                .get::<String>(SESSION_KEY)
                .filter(|locale| supported.contains(locale))
        });

    if locale.is_none() {
        let user: Option<User> = request.user().await.ok().flatten();
        locale = user
            .and_then(|user| user.locale)
            .filter(|locale| supported.contains(locale));
    }

    let locale = locale
        .or_else(|| negotiate(request.header("accept-language").unwrap_or_default(), &supported))
        .unwrap_or_else(|| config.content_default());

    laravel::context::add_hidden("locale", locale);

    next.run(request).await
}

/// Translates the messages the previous request flashed for this page, and the validation errors
/// in this request's own JSON responses (Precognition and API calls).
#[middleware]
pub async fn translate_messages(session: Session, request: Request, next: Next) -> Response {
    let locale = current();
    let catalog = catalog(&locale);

    if catalog.is_empty() {
        return next.run(request).await;
    }

    for key in FLASHED_ERRORS {
        if let Some(mut errors) = session.get::<Value>(key) {
            translate_strings(&catalog, &mut errors);
            session.put(key, errors);
        }
    }

    for key in FLASHED_MESSAGES {
        if let Some(message) = session.get::<String>(key) {
            session.put(key, catalog.translate(&message));
        }
    }

    if let Some(mut data) = session.get::<Value>(FLASHED_DATA)
        && let Some(toast) = data.get_mut("toast")
    {
        translate_strings(&catalog, toast);
        session.put(FLASHED_DATA, data);
    }

    let response = next.run(request).await;

    if response.status() != StatusCode::UNPROCESSABLE_ENTITY || !is_json(&response) {
        return response;
    }

    translate_error_body(&catalog, response).await
}

/// The current request's locale.
pub fn current() -> String {
    laravel::context::get_hidden("locale").unwrap_or_else(|| "en".to_owned())
}

/// Translates server text into the current request's language.
pub fn trans(text: &str) -> String {
    translate(&current(), text)
}

/// Translates server text into `locale`, filling `:name` placeholders after translating.
pub fn translate_with(locale: &str, text: &str, params: &[(&str, &str)]) -> String {
    let mut translated = translate(locale, text);

    for (name, value) in params {
        translated = translated.replace(&format!(":{name}"), value);
    }

    translated
}

pub fn translate(locale: &str, text: &str) -> String {
    let translated = catalog(locale).translate(text);
    if translated != text {
        return translated;
    }
    // Strings modules only know while running, such as a plugin's.
    crate::modules::translate_now(locale, text).unwrap_or(translated)
}

/// The interface strings for one frontend bundle in `locale`.
pub fn messages(locale: &str, bundle: Bundle) -> Arc<Map<String, Value>> {
    let catalog = catalog(locale);
    let files = match bundle {
        Bundle::Site => catalog.site.clone(),
        Bundle::Admin => catalog.admin.clone(),
    };

    let extra = crate::modules::translations_now(locale, bundle);
    if extra.is_empty() {
        return files;
    }
    let mut merged = (*files).clone();
    for (source, target) in extra {
        merged.entry(source).or_insert(Value::String(target));
    }
    Arc::new(merged)
}

/// The best supported locale for an `Accept-Language` header, by quality then order.
pub fn negotiate(header: &str, supported: &[String]) -> Option<String> {
    let mut ranges: Vec<(String, f32)> = header
        .split(',')
        .filter_map(|range| {
            let mut parts = range.trim().split(';');
            let tag = parts.next()?.trim().to_lowercase();
            let quality = parts
                .find_map(|part| part.trim().strip_prefix("q=").and_then(|q| q.parse::<f32>().ok()))
                .unwrap_or(1.0);
            (!tag.is_empty()).then_some((tag, quality))
        })
        .collect();

    ranges.sort_by(|a, b| b.1.total_cmp(&a.1));

    ranges
        .into_iter()
        .filter(|(_, quality)| *quality > 0.0)
        .find_map(|(tag, _)| {
            let primary = tag.split('-').next().unwrap_or(&tag).to_owned();
            supported
                .iter()
                .find(|locale| **locale == tag || **locale == primary)
                .cloned()
        })
}

#[derive(Default)]
struct Catalog {
    site: Arc<Map<String, Value>>,
    admin: Arc<Map<String, Value>>,
    messages: HashMap<String, String>,
    attributes: HashMap<String, String>,
    templates: Vec<Template>,
}

impl Catalog {
    fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    fn translate(&self, text: &str) -> String {
        if let Some(translated) = self.messages.get(text) {
            return translated.clone();
        }

        for template in &self.templates {
            if let Some(values) = template.capture(text) {
                return template.fill(&values, |name, value| match name {
                    "attribute" | "Attribute" | "ATTRIBUTE" | "other" => self.attribute(value),
                    _ => value.to_owned(),
                });
            }
        }

        text.to_owned()
    }

    fn attribute(&self, name: &str) -> String {
        self.attributes
            .get(&name.to_lowercase())
            .cloned()
            .unwrap_or_else(|| name.to_owned())
    }
}

/// A message template split into literal text and `:name` placeholders.
struct Template {
    parts: Vec<Part>,
    translation: String,
}

enum Part {
    Text(String),
    Placeholder(String),
}

impl Template {
    fn parse(source: &str, translation: &str) -> Option<Self> {
        let parts = split_placeholders(source);

        parts
            .iter()
            .any(|part| matches!(part, Part::Placeholder(_)))
            .then(|| Self {
                parts,
                translation: translation.to_owned(),
            })
    }

    fn literal_length(&self) -> usize {
        self.parts
            .iter()
            .map(|part| match part {
                Part::Text(text) => text.len(),
                Part::Placeholder(_) => 0,
            })
            .sum()
    }

    /// The placeholder values if `message` is this template with values filled in.
    fn capture<'a>(&self, message: &'a str) -> Option<Vec<(&str, &'a str)>> {
        let mut rest = message;
        let mut values = Vec::new();
        let mut parts = self.parts.iter().peekable();

        while let Some(part) = parts.next() {
            match part {
                Part::Text(text) => rest = rest.strip_prefix(text.as_str())?,
                Part::Placeholder(name) => {
                    let end = match parts.peek() {
                        Some(Part::Text(next)) => rest.find(next.as_str())?,
                        Some(Part::Placeholder(_)) => return None,
                        None => rest.len(),
                    };
                    if end == 0 {
                        return None;
                    }
                    values.push((name.as_str(), &rest[..end]));
                    rest = &rest[end..];
                }
            }
        }

        rest.is_empty().then_some(values)
    }

    fn fill(&self, values: &[(&str, &str)], translate: impl Fn(&str, &str) -> String) -> String {
        let mut output = String::new();

        for part in split_placeholders(&self.translation) {
            match part {
                Part::Text(text) => output.push_str(&text),
                Part::Placeholder(name) => match values.iter().find(|(key, _)| *key == name) {
                    Some((key, value)) => output.push_str(&translate(key, value)),
                    None => {
                        output.push(':');
                        output.push_str(&name);
                    }
                },
            }
        }

        output
    }
}

fn split_placeholders(source: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut text = String::new();
    let mut chars = source.char_indices().peekable();

    while let Some((index, c)) = chars.next() {
        let starts_name = c == ':' && chars.peek().is_some_and(|(_, next)| next.is_ascii_alphabetic());

        if !starts_name {
            text.push(c);
            continue;
        }

        let start = index + 1;
        let mut end = start;
        while let Some((next_index, next)) = chars.peek().copied() {
            if next.is_ascii_alphanumeric() || next == '_' {
                end = next_index + next.len_utf8();
                chars.next();
            } else {
                break;
            }
        }

        if !text.is_empty() {
            parts.push(Part::Text(std::mem::take(&mut text)));
        }
        parts.push(Part::Placeholder(source[start..end].to_owned()));
    }

    if !text.is_empty() {
        parts.push(Part::Text(text));
    }

    parts
}

fn translate_strings(catalog: &Catalog, value: &mut Value) {
    match value {
        Value::String(text) => *text = catalog.translate(text),
        Value::Array(items) => items.iter_mut().for_each(|item| translate_strings(catalog, item)),
        Value::Object(map) => map.values_mut().for_each(|item| translate_strings(catalog, item)),
        _ => {}
    }
}

fn is_json(response: &Response) -> bool {
    response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"))
}

async fn translate_error_body(catalog: &Catalog, response: Response) -> Response {
    let (mut parts, body) = response.into_http().into_parts();
    let Ok(bytes) = to_bytes(body, MAX_ERROR_BODY).await else {
        return Response::from_http(laravel::axum::http::Response::from_parts(parts, Body::empty()));
    };

    let Ok(mut json) = serde_json::from_slice::<Value>(&bytes) else {
        return Response::from_http(laravel::axum::http::Response::from_parts(parts, Body::from(bytes)));
    };

    if let Some(message) = json.get_mut("message") {
        translate_strings(catalog, message);
    }
    if let Some(errors) = json.get_mut("errors") {
        translate_strings(catalog, errors);
    }

    parts.headers.remove("content-length");

    Response::from_http(laravel::axum::http::Response::from_parts(
        parts,
        Body::from(json.to_string()),
    ))
}

fn catalog(locale: &str) -> Arc<Catalog> {
    static CATALOGS: OnceLock<HashMap<String, Arc<Catalog>>> = OnceLock::new();

    CATALOGS.get_or_init(load).get(locale).cloned().unwrap_or_default()
}

fn load() -> HashMap<String, Arc<Catalog>> {
    let directory = laravel::config().app.base_path.join("resources/lang");
    let mut catalogs = HashMap::new();

    let Ok(entries) = std::fs::read_dir(&directory) else {
        return catalogs;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(locale) = path.file_name().and_then(|name| name.to_str()).map(str::to_owned) else {
            continue;
        };

        // Installed modules ship their own strings in modules/<name>/lang/<locale>/.
        let mut directories = vec![path];
        directories.extend(crate::modules::installed().iter().map(|module| {
            laravel::config()
                .app
                .base_path
                .join("modules")
                .join(module.name())
                .join("lang")
                .join(&locale)
        }));
        catalogs.insert(locale, Arc::new(load_catalog(&directories)));
    }

    catalogs
}

/// One locale's catalog from the core's folder and then each module's. The core's translation of
/// a string wins, so a module can't change the core's wording.
fn load_catalog(directories: &[std::path::PathBuf]) -> Catalog {
    let read = |name: &str| -> Map<String, Value> {
        let mut merged = Map::new();
        for directory in directories {
            let Some(Value::Object(map)) = std::fs::read_to_string(directory.join(name))
                .ok()
                .and_then(|source| serde_json::from_str(&source).ok())
            else {
                continue;
            };
            for (key, value) in map {
                match (merged.get_mut(&key), value) {
                    (Some(Value::Object(existing)), Value::Object(more)) => {
                        for (key, value) in more {
                            existing.entry(key).or_insert(value);
                        }
                    }
                    (Some(_), _) => {}
                    (None, value) => {
                        merged.insert(key, value);
                    }
                }
            }
        }
        merged
    };

    let strings = |value: Option<&Value>| -> HashMap<String, String> {
        value
            .and_then(Value::as_object)
            .map(|map| {
                map.iter()
                    .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default()
    };

    let server = read("server.json");
    let messages = strings(server.get("messages"));
    let attributes = strings(server.get("attributes"))
        .into_iter()
        .map(|(key, value)| (key.to_lowercase(), value))
        .collect();

    // Most specific first; templates as specific as each other in a fixed order, so the same
    // message is never translated two ways from one run to the next.
    let mut sources: Vec<(&String, &String)> = messages.iter().collect();
    sources.sort();
    let mut templates: Vec<Template> = sources
        .into_iter()
        .filter_map(|(source, translation)| Template::parse(source, translation))
        .collect();
    templates.sort_by_key(|template| std::cmp::Reverse(template.literal_length()));

    Catalog {
        site: Arc::new(read("site.json")),
        admin: Arc::new(read("admin.json")),
        messages,
        attributes,
        templates,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{Catalog, Template, negotiate};

    #[test]
    fn i18n_1_negotiates_accept_language() {
        let supported = vec!["en".to_owned(), "ja".to_owned()];

        assert_eq!(negotiate("ja-JP,ja;q=0.9,en;q=0.8", &supported).as_deref(), Some("ja"));
        assert_eq!(negotiate("fr-FR, en;q=0.5", &supported).as_deref(), Some("en"));
        assert_eq!(negotiate("de, fr", &supported), None);
        assert_eq!(negotiate("en;q=0, ja;q=0.1", &supported).as_deref(), Some("ja"));
    }

    fn catalog(entries: &[(&str, &str)], attributes: &[(&str, &str)]) -> Catalog {
        let messages: HashMap<String, String> = entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        let mut templates: Vec<Template> = messages
            .iter()
            .filter_map(|(source, translation)| Template::parse(source, translation))
            .collect();
        templates.sort_by_key(|template| std::cmp::Reverse(template.literal_length()));

        Catalog {
            messages,
            attributes: attributes
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
            templates,
            ..Catalog::default()
        }
    }

    #[test]
    fn i18n_4_validation_messages_are_translated_with_their_values() {
        let catalog = catalog(
            &[
                ("The :attribute field is required.", ":attributeを入力してください。"),
                (
                    "The :attribute field is required when :other is :value.",
                    ":otherが:valueの場合、:attributeを入力してください。",
                ),
                (
                    "The :attribute field must not be greater than :max characters.",
                    ":attributeは:max文字以内で入力してください。",
                ),
                ("Page saved.", "ページを保存しました。"),
            ],
            &[("email", "メールアドレス"), ("site name", "サイト名")],
        );

        assert_eq!(
            catalog.translate("The email field is required."),
            "メールアドレスを入力してください。"
        );
        assert_eq!(
            catalog.translate("The site name field must not be greater than 80 characters."),
            "サイト名は80文字以内で入力してください。"
        );
        assert_eq!(
            catalog.translate("The email field is required when site name is x."),
            "サイト名がxの場合、メールアドレスを入力してください。"
        );
        assert_eq!(catalog.translate("Page saved."), "ページを保存しました。");
        assert_eq!(catalog.translate("Something new."), "Something new.");
        assert_eq!(
            catalog.translate("The nickname field is required."),
            "nicknameを入力してください。"
        );
    }
}
