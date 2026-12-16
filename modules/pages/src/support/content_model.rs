//! Content types defined in the admin (Admin → Content model), per site. A definition is data
//! within the closed set of field kinds in `content_types`: it picks kinds, limits and labels, never
//! code or templates, so its items are checked and shown by the same validators and renderers as a
//! type declared in Rust (see docs/content-types.md).
//!
//! Each application keeps the definitions it has loaded in a `Registry` (a config section, so every
//! test app has its own). Every process loads them at boot and checks again every few seconds, and
//! a save reloads them at once, so `content_types::all()` and friends stay synchronous.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex, RwLock};

use laravel::validation::{InvalidInput, invalid};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::ContentModel;
use crate::support::content_types::{self, Action, ContentType, Field, FieldKind};
use cms_kernel::models::role::Permission;

/// How often each process looks for definitions changed by another process.
const POLL_SECONDS: u64 = 5;
/// The most fields a type, or one of its groups, may have.
pub const MAX_FIELDS: usize = 50;
pub const MAX_GROUP_FIELDS: usize = 20;
pub const MAX_OPTIONS: usize = 50;

/// Sidebar icons a defined type may use. They're bundled at build time (the build scans this file),
/// so nothing is fetched at runtime; `resources/js/admin/lib/content-icons.ts` lists the same ones.
pub const ICONS: &[&str] = &[
    "i-lucide-file-text",
    "i-lucide-calendar",
    "i-lucide-briefcase",
    "i-lucide-book-open",
    "i-lucide-map-pin",
    "i-lucide-users",
    "i-lucide-user",
    "i-lucide-star",
    "i-lucide-tag",
    "i-lucide-shopping-bag",
    "i-lucide-graduation-cap",
    "i-lucide-circle-help",
    "i-lucide-megaphone",
    "i-lucide-image",
    "i-lucide-video",
    "i-lucide-music",
    "i-lucide-trophy",
    "i-lucide-building",
    "i-lucide-heart",
    "i-lucide-lightbulb",
    "i-lucide-timer",
    "i-lucide-clock",
    "i-lucide-chart-column",
    "i-lucide-puzzle",
    "i-lucide-mail",
    "i-lucide-list-checks",
];

/// First path segments a defined type's prefix may not take: the site's own addresses. A route
/// always wins over a defined type, so a clash would only hide the type; `tests/content_model.rs`
/// checks this list covers every route the app registers.
pub const RESERVED_PREFIXES: &[&str] = &[
    "admin",
    "api",
    "pages",
    "blog",
    "tags",
    "login",
    "logout",
    "register",
    "forgot-password",
    "reset-password",
    "confirm-password",
    "two-factor-challenge",
    "email",
    "settings",
    "account",
    "impersonate",
    "sitemap.xml",
    "robots.txt",
    "up",
    "build",
    "storage",
    "media",
    "images",
    "img",
    "broadcasting",
    "locale",
    "passkeys",
    "user",
    "magic-link",
    "auth",
    "feeds",
    "feed",
    "search",
    "examples",
    "contact",
    "forms",
    "calendar",
    "events",
    "newsletter",
    "comments",
    "reports",
    "people",
    "submissions",
    "consent",
    "csp-report",
    "og",
    "manifest.webmanifest",
    "sw.js",
    "offline",
    "fonts",
    "mcp",
    "oauth",
    ".well-known",
    "favicon.ico",
    "plugins",
    "unsubscribe",
    "preview",
    "content",
    "health",
    "metrics",
    "feature-flags",
    "events.ics",
    "events.json",
    "event-sign-ups",
    "maps",
    "dashboard",
    "verify-email",
    "csp-reports",
    "clicks",
    "icons",
    "feed.xml",
    "_workflow",
    "analytics",
    "web-push",
    "pdf",
    "q",
    "qr.svg",
    "bookings",
    "feedback",
];

/// A field of a defined type, in the same JSON shape as a declared `Field` (`ContentField` in
/// TypeScript), so the admin edits both with one form.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "FieldDefinition")]
pub struct FieldDef {
    pub key: String,
    pub label: String,
    #[serde(flatten)]
    #[ts(flatten)]
    pub kind: KindDef,
    #[serde(default)]
    pub required: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, rename = "FieldKindDefinition")]
pub enum KindDef {
    Text { max: usize },
    LongText { max: usize },
    Markdown { max: usize },
    Number { min: i64, max: i64 },
    Toggle,
    Date,
    DateTime,
    Choice { options: Vec<(String, String)> },
    Media { many: bool },
    Reference { types: Vec<String>, many: bool },
    Link,
    Colour,
    Location,
    Phone,
    Money,
    Address,
    Hours,
    Group { fields: Vec<FieldDef>, max: usize },
}

/// The types each site defines, as this application last loaded them.
#[derive(Default)]
pub struct Registry {
    by_site: RwLock<HashMap<u64, Arc<Vec<&'static ContentType>>>>,
}

/// The current application's registry; every app registers one in `app.rs`.
fn registry() -> Option<Arc<laravel::config::Config>> {
    let config = laravel::config();
    config.get::<Registry>().is_some().then_some(config)
}

/// The types `site` defines, newest definitions as last loaded.
pub fn on(site: u64) -> Arc<Vec<&'static ContentType>> {
    registry()
        .and_then(|config| {
            let registry = config.get::<Registry>()?;
            registry.by_site.read().ok()?.get(&site).cloned()
        })
        .unwrap_or_default()
}

/// The types the current site defines.
pub fn here() -> Arc<Vec<&'static ContentType>> {
    on(cms_kernel::support::sites::current_id())
}

/// Loads every site's definitions into this application's registry, replacing what it held.
pub async fn load() -> laravel::Result<()> {
    let mut by_site: HashMap<u64, Vec<&'static ContentType>> = HashMap::new();
    for row in ContentModel::query().order_by(ContentModel::id).get().await? {
        match build(&row) {
            Some(kind) => by_site.entry(row.site_id).or_default().push(kind),
            None => tracing::warn!(
                key = row.key,
                site = row.site_id,
                "a stored content type couldn't be read"
            ),
        }
    }

    if let Some(config) = registry()
        && let Some(registry) = config.get::<Registry>()
        && let Ok(mut held) = registry.by_site.write()
    {
        *held = by_site
            .into_iter()
            .map(|(site, kinds)| (site, Arc::new(kinds)))
            .collect();
    }
    Ok(())
}

/// Keeps this process's registry current: definitions saved by another process (the admin, when
/// the site runs separately) show up within `POLL_SECONDS`.
pub fn keep_loaded() {
    laravel::task::spawn(async {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(POLL_SECONDS)).await;
            if let Err(error) = load().await {
                tracing::warn!(%error, "stored content types couldn't be reloaded");
            }
        }
    });
}

/// A row as the `ContentType` every other part of the CMS reads. Built once per distinct
/// definition: the strings are leaked so the type is `'static` like a declared one, and an
/// unchanged definition is never built twice.
fn build(row: &ContentModel) -> Option<&'static ContentType> {
    static BUILT: LazyLock<Mutex<HashMap<String, &'static ContentType>>> = LazyLock::new(Default::default);

    let fields: Vec<FieldDef> = serde_json::from_str(&row.fields).ok()?;
    let identity =
        serde_json::to_string(&(&row.key, &row.singular, &row.plural, &row.prefix, &row.icon, &fields)).ok()?;

    let mut built = BUILT.lock().ok()?;
    if let Some(kind) = built.get(&identity) {
        return Some(kind);
    }
    let icon = ICONS.iter().copied().find(|icon| *icon == row.icon).unwrap_or(ICONS[0]);
    let kind: &'static ContentType = Box::leak(Box::new(
        ContentType::new(
            intern(&row.key),
            intern(&row.singular),
            intern(&row.plural),
            intern(&row.prefix),
            icon,
            permissions(&row.key),
        )
        .fields(leak_fields(&fields)),
    ));
    built.insert(identity, kind);
    Some(kind)
}

/// The schema of a global (`support::globals`): a `ContentType` with no address, so its values go
/// through the same checks and rendering as an item's fields. Built once per distinct definition.
pub fn schema(key: &str, name: &str, fields: &[FieldDef]) -> &'static ContentType {
    static BUILT: LazyLock<Mutex<HashMap<String, &'static ContentType>>> = LazyLock::new(Default::default);

    let identity = serde_json::to_string(&(key, name, fields)).unwrap_or_default();
    let mut built = BUILT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(kind) = built.get(&identity) {
        return kind;
    }
    let (key, name) = (intern(key), intern(name));
    let kind: &'static ContentType = Box::leak(Box::new(
        ContentType::new(key, name, name, "", ICONS[0], [crate::permissions::GLOBALS_EDIT; 5])
            .fields(leak_fields(fields)),
    ));
    built.insert(identity, kind);
    kind
}

fn leak_fields(fields: &[FieldDef]) -> &'static [Field] {
    let fields: Vec<Field> = fields
        .iter()
        .map(|field| {
            let kind = match &field.kind {
                KindDef::Text { max } => FieldKind::Text { max: *max },
                KindDef::LongText { max } => FieldKind::LongText { max: *max },
                KindDef::Markdown { max } => FieldKind::Markdown { max: *max },
                KindDef::Number { min, max } => FieldKind::Number { min: *min, max: *max },
                KindDef::Toggle => FieldKind::Toggle,
                KindDef::Date => FieldKind::Date,
                KindDef::DateTime => FieldKind::DateTime,
                KindDef::Choice { options } => FieldKind::Choice {
                    options: Box::leak(
                        options
                            .iter()
                            .map(|(value, label)| (intern(value), intern(label)))
                            .collect::<Vec<_>>()
                            .into_boxed_slice(),
                    ),
                },
                KindDef::Media { many } => FieldKind::Media { many: *many },
                KindDef::Reference { types, many } => FieldKind::Reference {
                    types: Box::leak(
                        types
                            .iter()
                            .map(|key| intern(key))
                            .collect::<Vec<_>>()
                            .into_boxed_slice(),
                    ),
                    many: *many,
                },
                KindDef::Link => FieldKind::Link,
                KindDef::Colour => FieldKind::Colour,
                KindDef::Location => FieldKind::Location,
                KindDef::Phone => FieldKind::Phone,
                KindDef::Money => FieldKind::Money,
                KindDef::Address => FieldKind::Address,
                KindDef::Hours => FieldKind::Hours,
                KindDef::Group { fields, max } => FieldKind::Group {
                    fields: leak_fields(fields),
                    max: *max,
                },
            };
            let built = Field::new(intern(&field.key), intern(&field.label), kind);
            if field.required { built.required() } else { built }
        })
        .collect();
    Box::leak(fields.into_boxed_slice())
}

/// One `'static` copy of each distinct string, however many times definitions are reloaded.
fn intern(text: &str) -> &'static str {
    static STRINGS: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Default::default);
    let mut strings = STRINGS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(known) = strings.get(text) {
        return known;
    }
    let leaked: &'static str = Box::leak(text.to_owned().into_boxed_str());
    strings.insert(leaked);
    leaked
}

const ACTIONS: [(Action, &str); 5] = [
    (Action::View, "view"),
    (Action::Create, "create"),
    (Action::Edit, "edit"),
    (Action::Publish, "publish"),
    (Action::Delete, "delete"),
];

/// A defined type's five permissions: `content.{key}.view` … `content.{key}.delete`.
fn permissions(key: &str) -> [Permission; 5] {
    ACTIONS.map(|(_, action)| Permission::Module(intern(&format!("content.{key}.{action}"))))
}

/// The current site's defined types' permissions, for the roles editor.
pub fn site_permissions() -> Vec<Permission> {
    here()
        .iter()
        .flat_map(|kind| ACTIONS.map(|(action, _)| kind.permission(action)))
        .collect()
}

/// A defined type's permission by its key, while the type exists on the current site.
pub fn permission(key: &str) -> Option<Permission> {
    site_permissions()
        .into_iter()
        .find(|permission| permission.key() == key)
}

/// What a defined type's permission is called, in English.
pub fn permission_label(key: &str) -> Option<&'static str> {
    let (template, plural) = permission_template(key)?;
    Some(intern(&template.replace(":type", plural)))
}

/// A defined type's permission label as a translatable template with a `:type` placeholder, and
/// the type's plural name to fill it with.
pub fn permission_template(key: &str) -> Option<(&'static str, &'static str)> {
    let (kind, action) = here().iter().find_map(|kind| {
        ACTIONS
            .iter()
            .find(|(action, _)| kind.permission(*action).key() == key)
            .map(|(action, _)| (*kind, *action))
    })?;
    let template = match action {
        Action::View => "View all :type, including drafts",
        Action::Create => "Create :type",
        Action::Edit => "Edit :type",
        Action::Publish => "Publish and unpublish :type",
        Action::Delete => "Delete and restore :type",
    };
    Some((template, kind.plural))
}

/// A definition as submitted in the admin or by an AI tool.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "ContentTypeDefinition")]
pub struct Definition {
    pub key: String,
    pub singular: String,
    pub plural: String,
    pub prefix: String,
    pub icon: String,
    pub fields: Vec<FieldDef>,
}

/// Checks a definition before it's stored. `existing` is the row it replaces, if any: a type's
/// key never changes, and its prefix only while it has no items.
pub async fn check(definition: &Definition, existing: Option<&ContentModel>) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();
    // Switched-off modules' types too: switching one on mustn't find its key or address taken.
    let others: Vec<&'static ContentType> = content_types::declared()
        .into_iter()
        .chain(here().iter().copied())
        .filter(|kind| existing.is_none_or(|row| row.key != kind.key))
        .collect();

    match existing {
        Some(row) if row.key != definition.key => {
            errors.add("key", "A type's key can't change.");
        }
        Some(_) => {}
        None if !is_key(&definition.key, 2) => {
            errors.add(
                "key",
                "Use 2 to 40 lowercase letters, digits and underscores, starting with a letter.",
            );
        }
        None if others.iter().any(|kind| kind.key == definition.key) => {
            errors.add("key", "Another type already uses this key.");
        }
        None => {}
    }

    for (name, value) in [("singular", &definition.singular), ("plural", &definition.plural)] {
        if !is_label(value, 60) {
            errors.add(name, "Use 1 to 60 characters on one line.");
        }
    }

    let prefix = definition.prefix.as_str();
    if !is_prefix(prefix) {
        errors.add(
            "prefix",
            "Use 3 to 40 lowercase letters, digits and dashes, starting with a letter or digit.",
        );
    } else if RESERVED_PREFIXES.contains(&prefix)
        || looks_like_language(prefix)
        || crate::support::addresses::locale_of(prefix).is_some()
    {
        errors.add("prefix", "The site already uses this address.");
    } else if others.iter().any(|kind| kind.prefix == prefix) {
        errors.add("prefix", "Another type already uses this address.");
    } else if let Some(row) = existing
        && row.prefix != prefix
        && ContentModel::item_count(&row.key).await? > 0
    {
        errors.add("prefix", "The address can't change while the type has items.");
    }

    if !ICONS.contains(&definition.icon.as_str()) {
        errors.add("icon", "Choose one of the icons.");
    }

    let type_keys: BTreeSet<&str> = others
        .iter()
        .map(|kind| kind.key)
        .chain([definition.key.as_str()])
        .collect();
    check_fields(&definition.fields, "fields", MAX_FIELDS, true, &type_keys, &mut errors);

    match errors.is_empty() {
        true => Ok(()),
        false => Err(errors.into()),
    }
}

pub fn check_fields(
    fields: &[FieldDef],
    name: &str,
    most: usize,
    groups_allowed: bool,
    type_keys: &BTreeSet<&str>,
    errors: &mut InvalidInput,
) {
    if fields.len() > most {
        errors.add(
            name,
            match groups_allowed {
                true => "A type can have at most 50 fields.",
                false => "A group can have at most 20 fields.",
            },
        );
        return;
    }
    let mut seen = BTreeSet::new();
    for (index, field) in fields.iter().enumerate() {
        let at = format!("{name}.{index}");
        if !is_key(&field.key, 1) {
            errors.add(
                format!("{at}.key"),
                "Use up to 40 lowercase letters, digits and underscores, starting with a letter.",
            );
        } else if !seen.insert(field.key.as_str()) {
            errors.add(format!("{at}.key"), "Another field already uses this key.");
        }
        if !is_label(&field.label, 80) {
            errors.add(format!("{at}.label"), "Use 1 to 80 characters on one line.");
        }

        let within = |value: usize, top: usize| (1..=top).contains(&value);
        match &field.kind {
            KindDef::Text { max } if !within(*max, 1000) => {
                errors.add(format!("{at}.max"), "Allow from 1 to 1,000 characters.");
            }
            KindDef::LongText { max } if !within(*max, 20_000) => {
                errors.add(format!("{at}.max"), "Allow from 1 to 20,000 characters.");
            }
            KindDef::Markdown { max } if !within(*max, 100_000) => {
                errors.add(format!("{at}.max"), "Allow from 1 to 100,000 characters.");
            }
            KindDef::Number { min, max } => {
                const SAFE: i64 = 9_007_199_254_740_991;
                if min > max || *min < -SAFE || *max > SAFE {
                    errors.add(format!("{at}.max"), "The highest number can't be below the lowest.");
                }
            }
            KindDef::Choice { options } => {
                let values: BTreeSet<&str> = options.iter().map(|(value, _)| value.as_str()).collect();
                if options.is_empty() || options.len() > MAX_OPTIONS {
                    errors.add(format!("{at}.options"), "Give from 1 to 50 options.");
                } else if values.len() != options.len()
                    || options
                        .iter()
                        .any(|(value, label)| !is_option(value) || !is_label(label, 80))
                {
                    errors.add(
                        format!("{at}.options"),
                        "Each option needs its own value (letters, digits, dashes or underscores) and a label.",
                    );
                }
            }
            KindDef::Reference { types, .. } if types.iter().any(|key| !type_keys.contains(key.as_str())) => {
                errors.add(format!("{at}.types"), "Choose types this site has.");
            }
            KindDef::Group { fields, max } => {
                if !groups_allowed {
                    errors.add(format!("{at}.kind"), "Groups can't hold other groups.");
                } else if !within(*max, 100) {
                    errors.add(format!("{at}.max"), "Allow from 1 to 100 entries.");
                } else if fields.is_empty() {
                    errors.add(format!("{at}.fields"), "Give the group at least one field.");
                } else {
                    check_fields(
                        fields,
                        &format!("{at}.fields"),
                        MAX_GROUP_FIELDS,
                        false,
                        type_keys,
                        errors,
                    );
                }
            }
            _ => {}
        }
    }
}

/// `min` to 40 lowercase letters, digits and underscores, starting with a letter.
pub fn is_key(text: &str, min: usize) -> bool {
    (min..=40).contains(&text.len())
        && text.starts_with(|c: char| c.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_option(text: &str) -> bool {
    (1..=40).contains(&text.len()) && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn is_label(text: &str, max: usize) -> bool {
    let text = text.trim();
    !text.is_empty() && text.chars().count() <= max && !text.chars().any(char::is_control)
}

fn is_prefix(text: &str) -> bool {
    (3..=40).contains(&text.len())
        && text.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `pt-br`, `zh-hant`: a translation's address starts with its language, so a prefix can't look
/// like one.
fn looks_like_language(text: &str) -> bool {
    let letters = |part: &str| part.chars().all(|c| c.is_ascii_lowercase());
    match text.split_once('-') {
        Some((language, region)) => {
            language.len() == 2 && (2..=4).contains(&region.len()) && letters(language) && letters(region)
        }
        None => false,
    }
}

/// Adds a type, or replaces the definition of `existing`, once `definition` checks out. This
/// process sees it at once; the others within `POLL_SECONDS`.
pub async fn define(
    user: &cms_kernel::models::User,
    definition: &Definition,
    existing: Option<crate::models::ContentModel>,
) -> laravel::Result<ContentModel> {
    use laravel::model::{create, update};

    check(definition, existing.as_ref()).await?;
    let fields = serde_json::to_string(&definition.fields)?;
    let (singular, plural) = (definition.singular.trim(), definition.plural.trim());

    let (row, action, text) = match existing {
        Some(mut row) => {
            update!(row {
                singular: singular,
                plural: plural,
                prefix: &definition.prefix,
                icon: &definition.icon,
                fields: &fields,
            })
            .await?;
            (
                row,
                "content_type.updated",
                format!("Changed the content type {plural}"),
            )
        }
        None => {
            let row = create!(ContentModel {
                key: &definition.key,
                singular: singular,
                plural: plural,
                prefix: &definition.prefix,
                icon: &definition.icon,
                fields: &fields,
            })
            .await?;
            (row, "content_type.created", format!("Added the content type {plural}"))
        }
    };

    cms_kernel::support::audit::Entry::new(action, text)
        .by(user.id)
        .on("content_type", row.id)
        .record()
        .await;
    load().await?;
    cms_kernel::support::content_cache::changed().await?;
    Ok(row)
}

/// Removes a type that has no items left, trashed ones included: its items would otherwise turn
/// into pages.
pub async fn remove(user: &cms_kernel::models::User, row: ContentModel) -> laravel::Result<()> {
    if ContentModel::item_count(&row.key).await? > 0 {
        invalid!(content_type => "Delete this type's items first, including those in the trash.");
    }
    let (id, plural) = (row.id, row.plural.clone());
    row.delete().await?;

    cms_kernel::support::audit::Entry::new("content_type.deleted", format!("Removed the content type {plural}"))
        .by(user.id)
        .on("content_type", id)
        .record()
        .await;
    load().await?;
    cms_kernel::support::content_cache::changed().await?;
    Ok(())
}

/// A row's definition, for the form and the AI tools.
pub fn definition(row: &ContentModel) -> Definition {
    Definition {
        key: row.key.clone(),
        singular: row.singular.clone(),
        plural: row.plural.clone(),
        prefix: row.prefix.clone(),
        icon: row.icon.clone(),
        fields: serde_json::from_str(&row.fields).unwrap_or_default(),
    }
}
