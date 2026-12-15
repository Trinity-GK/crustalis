//! Content types: pages, posts, and whatever else the site publishes. Types are declared here in
//! code, by modules, or defined in the admin (`content_model`) from the same closed set of field
//! kinds, and every item is stored as a `Page` row so it shares revisions, translations, tags,
//! redirects, search and feeds (see `docs/content-types.md`).

use std::collections::BTreeMap;

use laravel::time::civil::Date;
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::models::Page;
use crate::support::local::{self, Local};
use crate::support::{money, opening_hours, phones, postal};
use cms_kernel::models::User;
use cms_kernel::models::role::Permission;
use cms_kernel::support::i18n;
use cms_module_media::models::Media;

/// What a field holds. Each kind has one validator here and one input in the admin
/// (`ContentFields.vue`), and is shown on the site by `Show.vue`; nothing else is ever stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, rename = "ContentFieldKind")]
pub enum FieldKind {
    /// One line of plain text, at most `max` characters.
    Text { max: usize },
    /// Plain text over several lines, at most `max` characters.
    LongText { max: usize },
    /// Markdown, at most `max` characters, rendered on the site like a page body.
    Markdown { max: usize },
    /// A whole number from `min` to `max`.
    Number { min: i64, max: i64 },
    /// Yes or no.
    Toggle,
    /// A calendar day, `YYYY-MM-DD`.
    Date,
    /// A day and a time of day on the wall clock, `YYYY-MM-DDTHH:MM`, with no time zone: the
    /// type's own fields say where, as an event's time zone does.
    DateTime,
    /// One of `options`, as `(value, label)`.
    Choice {
        #[ts(type = "Array<[string, string]>")]
        options: &'static [(&'static str, &'static str)],
    },
    /// Files from the media library, by id: one, or up to 50 with `many`.
    Media { many: bool },
    /// Other items of the site, by id: of the content types named in `types` (any type when empty),
    /// one or up to 50 with `many`.
    Reference {
        #[ts(type = "Array<string>")]
        types: &'static [&'static str],
        many: bool,
    },
    /// An address: `https://…`, `http://…`, `mailto:…` or a path on this site.
    Link,
    /// A colour, `#rrggbb`.
    Colour,
    /// A place: coordinates (`lat`, `lng`), with a name and an address when it has them. The maps
    /// module picks it on a map and shows it on one.
    Location,
    /// A phone number, stored as E.164 (`+31201234567`); without a country code it's read as the
    /// site's country's (`support::phones`).
    Phone,
    /// An amount in the currency's smallest unit and the currency, `{"amount": 1999, "currency":
    /// "EUR"}` (`support::money`).
    Money,
    /// A postal address: street, city, region, postal code and country, with coordinates when the
    /// maps module places it (`support::postal`).
    Address,
    /// Opening hours: a week of times and exceptions by date (`support::opening_hours`).
    Hours,
    /// A list of up to `max` entries, each with its own values for `fields`, such as a recipe's
    /// ingredients. Its fields can be of any kind but another group: groups don't nest.
    Group {
        #[ts(as = "Vec<Field>")]
        fields: &'static [Field],
        max: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ContentField")]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    #[serde(flatten)]
    #[ts(flatten)]
    pub kind: FieldKind,
    pub required: bool,
}

impl Field {
    /// An optional field; `.required()` makes it required.
    pub const fn new(key: &'static str, label: &'static str, kind: FieldKind) -> Self {
        Self {
            key,
            label,
            kind,
            required: false,
        }
    }

    pub const fn required(mut self) -> Self {
        self.required = true;
        self
    }
}

/// How many files or items a `many` field holds at most.
pub const MANY: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    View,
    Create,
    Edit,
    Publish,
    Delete,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContentType {
    pub key: &'static str,
    pub singular: &'static str,
    pub plural: &'static str,
    /// The first segment of an item's address: `/blog/{slug}`.
    pub prefix: &'static str,
    /// The admin sidebar's icon, such as `i-lucide-calendar`.
    pub icon: &'static str,
    #[serde(skip)]
    #[ts(skip)]
    permissions: [Permission; 5],
    pub fields: &'static [Field],
    /// The module serves `/{prefix}` itself, as the events module's calendar does; the items'
    /// own addresses stay the pages module's.
    #[serde(skip)]
    #[ts(skip)]
    pub own_list: bool,
    /// The module shows the fields on the item's page itself, so the site's generic list of them
    /// is left out.
    #[serde(skip)]
    #[ts(skip)]
    pub own_fields: bool,
}

pub const PAGE: ContentType = ContentType {
    key: "page",
    singular: "Page",
    plural: "Pages",
    prefix: "pages",
    icon: "i-lucide-file-text",
    permissions: [
        crate::permissions::PAGES_VIEW,
        crate::permissions::PAGES_CREATE,
        crate::permissions::PAGES_EDIT,
        crate::permissions::PAGES_PUBLISH,
        crate::permissions::PAGES_DELETE,
    ],
    fields: &[],
    own_list: false,
    own_fields: false,
};

pub const POST: ContentType = ContentType {
    key: "post",
    singular: "Post",
    plural: "Posts",
    prefix: "blog",
    icon: "i-lucide-newspaper",
    permissions: [
        crate::permissions::POSTS_VIEW,
        crate::permissions::POSTS_CREATE,
        crate::permissions::POSTS_EDIT,
        crate::permissions::POSTS_PUBLISH,
        crate::permissions::POSTS_DELETE,
    ],
    fields: &[
        Field::new("byline", "Byline", FieldKind::Text { max: 120 }),
        Field::new("reviewed_on", "Last reviewed", FieldKind::Date),
    ],
    own_list: false,
    own_fields: false,
};

/// The core's own types. Modules add theirs with `PageHooks::content_types`.
pub const CORE: [&ContentType; 2] = [&PAGE, &POST];

/// The core's own types, as before modules could add theirs (1.2 and earlier).
#[deprecated(since = "1.3.0", note = "use `all()`, which includes modules' types, or `CORE`")]
pub const ALL: [&ContentType; 2] = CORE;

/// Every type the site serves: the core's, each switched-on module's, then the ones the current
/// site defines in the admin.
pub fn all() -> Vec<&'static ContentType> {
    CORE.into_iter().chain(added()).collect()
}

/// The types beyond pages and posts: modules' and the current site's defined ones. Each gets a
/// sidebar entry and its own address on the site.
pub fn added() -> Vec<&'static ContentType> {
    from_modules()
        .into_iter()
        .chain(crate::support::content_model::here().iter().copied())
        .collect()
}

/// The switched-on modules' types, which the kernel gives their site addresses and sidebar entries.
pub fn from_modules() -> Vec<&'static ContentType> {
    crate::hooks::content_types(&cms_kernel::modules::enabled(&laravel::config()))
}

pub fn find(key: &str) -> Option<&'static ContentType> {
    all().into_iter().find(|kind| kind.key == key)
}

/// Whether the site serves items of `kind`: not when it's a switched-off module's.
pub fn is_served(kind: &ContentType) -> bool {
    all().into_iter().any(|served| served.key == kind.key)
}

/// The type whose site addresses start with `/{prefix}`.
pub fn by_prefix(prefix: &str) -> Option<&'static ContentType> {
    all().into_iter().find(|kind| kind.prefix == prefix)
}

/// The types declared in code: the core's and every installed module's, switched on or not.
pub fn declared() -> Vec<&'static ContentType> {
    CORE.into_iter()
        .chain(crate::hooks::content_types(cms_kernel::modules::installed()))
        .collect()
}

/// The type of a stored item; rows from before types existed are pages. A switched-off module's
/// items keep their type (and so stay off the site) rather than turning into pages.
pub fn of(page: &Page) -> &'static ContentType {
    declared()
        .into_iter()
        .chain(crate::support::content_model::on(page.site_id).iter().copied())
        .find(|kind| kind.key == page.content_type)
        .unwrap_or(&PAGE)
}

impl ContentType {
    /// A type, as modules declare theirs: each of the five permissions (view, create, edit,
    /// publish, delete) is usually a `Permission::Module` the module also lists in
    /// `Module::permissions`.
    pub const fn new(
        key: &'static str,
        singular: &'static str,
        plural: &'static str,
        prefix: &'static str,
        icon: &'static str,
        permissions: [Permission; 5],
    ) -> Self {
        Self {
            key,
            singular,
            plural,
            prefix,
            icon,
            permissions,
            fields: &[],
            own_list: false,
            own_fields: false,
        }
    }

    pub const fn fields(mut self, fields: &'static [Field]) -> Self {
        self.fields = fields;
        self
    }

    /// The module serves the type's list at `/{prefix}` itself.
    pub const fn own_list(mut self) -> Self {
        self.own_list = true;
        self
    }

    /// The module shows the type's fields itself (in its page section), so an item's page on the
    /// site doesn't list them.
    pub const fn own_fields(mut self) -> Self {
        self.own_fields = true;
        self
    }

    pub fn permission(&self, action: Action) -> Permission {
        self.permissions[action as usize]
    }

    pub async fn allows(&self, user: &User, action: Action) -> laravel::Result<bool> {
        user.can_do(self.permission(action)).await
    }

    /// `/{prefix}/{address}` in the default language, `/{locale}/{prefix}/{address}` in the others,
    /// unless a module names languages otherwise (`support::addresses`).
    pub fn path(&self, locale: &str, address: &str) -> String {
        crate::support::addresses::path(locale, self.prefix, address)
    }

    /// Checks submitted field values against this type's schema and returns them as the JSON
    /// stored in `pages.fields`. Unknown keys are refused rather than kept: nothing the schema
    /// doesn't name is ever stored or rendered. Files must be in the site's library and references
    /// must be items of this site (not `own_id`, the item itself) of the types the field names.
    pub async fn check(&self, input: &Map<String, Value>, own_id: Option<u64>) -> laravel::Result<Option<String>> {
        let mut errors = InvalidInput::new();
        let mut values = Map::new();
        let local = local::local().await?;

        for key in input.keys() {
            if !self.fields.iter().any(|field| field.key == key) {
                errors.add(format!("fields.{key}"), "This field is not part of this content type.");
            }
        }

        for field in self.fields {
            let value = input.get(field.key).unwrap_or(&Value::Null);
            let name = format!("fields.{}", field.key);
            if let Some(value) = check_field(field, value, own_id, field.required, &name, &local, &mut errors).await? {
                values.insert(field.key.to_owned(), value);
            }
        }

        if !errors.is_empty() {
            return Err(errors.into());
        }

        Ok((!values.is_empty()).then(|| Value::Object(values).to_string()))
    }

    /// The stored field values this type still knows about, by key. Values saved before a field
    /// changed kind come back as stored; the form and the site skip what they can't show.
    pub fn values(&self, page: &Page) -> BTreeMap<String, Value> {
        let stored: BTreeMap<String, Value> = page
            .fields
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default();

        stored
            .into_iter()
            .filter(|(key, _)| self.fields.iter().any(|field| field.key == key))
            .collect()
    }

    /// The fields a translation has its own copy of: text, long text and Markdown, and groups
    /// with any of those (a translation has the whole group, so its entries can differ). The others
    /// (numbers, dates, files, references…) are the same in every language.
    pub fn translatable(&self) -> impl Iterator<Item = &'static Field> {
        self.fields.iter().filter(|field| {
            is_text(field.kind)
                || match field.kind {
                    FieldKind::Group { fields, .. } => fields.iter().any(|field| is_text(field.kind)),
                    _ => false,
                }
        })
    }

    /// Checks a translation's fields like `check`, but only the translatable ones, and none is
    /// required (a missing translation falls back to the original's value).
    pub async fn check_translation(&self, input: &Map<String, Value>, own_id: u64) -> laravel::Result<Option<String>> {
        let mut errors = InvalidInput::new();
        let mut values = Map::new();
        let local = local::local().await?;

        for key in input.keys() {
            if !self.translatable().any(|field| field.key == key) {
                errors.add(format!("fields.{key}"), "This field is not part of this content type.");
            }
        }
        for field in self.translatable() {
            let value = input.get(field.key).unwrap_or(&Value::Null);
            let name = format!("fields.{}", field.key);
            if let Some(value) = check_field(field, value, Some(own_id), false, &name, &local, &mut errors).await? {
                values.insert(field.key.to_owned(), value);
            }
        }

        if !errors.is_empty() {
            return Err(errors.into());
        }
        Ok((!values.is_empty()).then(|| Value::Object(values).to_string()))
    }

    /// The item's fields as a reader of `translation` gets them: the translation's text where it
    /// has some, the original's for everything else.
    pub fn translated_fields(&self, page: &Page, translation: &crate::models::PageTranslation) -> Option<String> {
        let mut values: Map<String, Value> = self.values(page).into_iter().collect();
        let translated: Map<String, Value> = translation
            .fields
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default();
        for field in self.translatable() {
            if let Some(value) = translated.get(field.key) {
                values.insert(field.key.to_owned(), value.clone());
            }
        }
        (!values.is_empty()).then(|| Value::Object(values).to_string())
    }

    /// The media-library files the item's fields use, for "where is this file used".
    pub fn media_ids(&self, page: &Page) -> Vec<u64> {
        let values = self.values(page);
        leaves(self.fields, &values)
            .into_iter()
            .filter(|(field, _)| matches!(field.kind, FieldKind::Media { .. }))
            .flat_map(|(_, value)| ids(value))
            .collect()
    }
}

fn is_text(kind: FieldKind) -> bool {
    matches!(
        kind,
        FieldKind::Text { .. } | FieldKind::LongText { .. } | FieldKind::Markdown { .. }
    )
}

/// Every stored value with the field it belongs to, a group's entries' values included.
fn leaves<'a>(fields: &'static [Field], values: &'a BTreeMap<String, Value>) -> Vec<(&'static Field, &'a Value)> {
    let mut found = Vec::new();
    for field in fields {
        let Some(value) = values.get(field.key) else { continue };
        match field.kind {
            FieldKind::Group { fields: inner, .. } => {
                for row in value.as_array().into_iter().flatten().filter_map(Value::as_object) {
                    for sub in inner {
                        if let Some(value) = row.get(sub.key) {
                            found.push((sub, value));
                        }
                    }
                }
            }
            _ => found.push((field, value)),
        }
    }
    found
}

/// Checks one submitted value against its field, adding what's wrong to `errors` under `name`:
/// the value to store, or `None` when it's empty or wrong. A group's entries are checked field by
/// field, each error under `name.<entry>.<field>`; entries left blank are dropped.
async fn check_field(
    field: &Field,
    value: &Value,
    own_id: Option<u64>,
    required: bool,
    name: &str,
    local: &Local,
    errors: &mut InvalidInput,
) -> laravel::Result<Option<Value>> {
    let FieldKind::Group { fields, max } = field.kind else {
        return check_leaf(field, value, own_id, required, name, local, errors).await;
    };

    let rows = match value {
        Value::Null => Vec::new(),
        Value::Array(rows) => rows.clone(),
        _ => {
            errors.add(name, message(field, "The :field must be a list of entries.", &[]));
            return Ok(None);
        }
    };
    if rows.len() > max {
        errors.add(
            name,
            message(field, "The :field takes at most :max.", &[("max", &max.to_string())]),
        );
        return Ok(None);
    }

    let mut kept = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let entry = format!("{name}.{index}");
        let Some(row) = row.as_object() else {
            errors.add(
                entry,
                message(field, "Each entry of the :field must be a group of fields.", &[]),
            );
            continue;
        };
        for key in row.keys() {
            if !fields.iter().any(|sub| sub.key == key) {
                errors.add(format!("{entry}.{key}"), "This field is not part of this content type.");
            }
        }
        // A blank entry (an empty row left in the form) is dropped rather than refused.
        let blank = fields
            .iter()
            .all(|sub| accept(sub, row.get(sub.key).unwrap_or(&Value::Null), local) == Ok(None));
        if blank {
            continue;
        }
        let mut values = Map::new();
        for sub in fields {
            if matches!(sub.kind, FieldKind::Group { .. }) {
                errors.add(format!("{entry}.{}", sub.key), "Groups can't hold other groups.");
                continue;
            }
            let value = row.get(sub.key).unwrap_or(&Value::Null);
            let sub_name = format!("{entry}.{}", sub.key);
            if let Some(value) = check_leaf(sub, value, own_id, sub.required, &sub_name, local, errors).await? {
                values.insert(sub.key.to_owned(), value);
            }
        }
        kept.push(Value::Object(values));
    }

    if kept.is_empty() {
        if required {
            errors.add(name, message(field, "Fill in the :field.", &[]));
        }
        return Ok(None);
    }
    Ok(Some(Value::Array(kept)))
}

/// `check_field` for a field that isn't a group.
async fn check_leaf(
    field: &Field,
    value: &Value,
    own_id: Option<u64>,
    required: bool,
    name: &str,
    local: &Local,
    errors: &mut InvalidInput,
) -> laravel::Result<Option<Value>> {
    match accept(field, value, local) {
        Ok(None) => {
            if required {
                errors.add(name, message(field, "Fill in the :field.", &[]));
            }
            Ok(None)
        }
        Ok(Some(value)) => match exists(field, &value, own_id).await? {
            Ok(()) => Ok(Some(value)),
            Err(problem) => {
                errors.add(name, problem);
                Ok(None)
            }
        },
        Err(problem) => {
            errors.add(name, problem);
            Ok(None)
        }
    }
}

/// The ids in a media or reference value: one id, or a list of them.
pub fn ids(value: &Value) -> Vec<u64> {
    match value {
        Value::Array(items) => items.iter().filter_map(Value::as_u64).collect(),
        other => other.as_u64().into_iter().collect(),
    }
}

/// A validation message in the current language, with `:field` filled in with the field's label.
fn message(field: &Field, text: &str, params: &[(&str, &str)]) -> String {
    let locale = i18n::current();
    let label = i18n::translate(&locale, field.label);
    let mut all = vec![("field", label.as_str())];
    all.extend_from_slice(params);
    i18n::translate_with(&locale, text, &all)
}

/// One submitted value checked against its field: `None` when it's empty, the value to store
/// otherwise, or what's wrong with it.
fn accept(field: &Field, value: &Value, local: &Local) -> Result<Option<Value>, String> {
    let text = match value {
        Value::Null => return Ok(None),
        Value::String(text) => Some(text.trim()),
        _ => None,
    };
    if text == Some("") {
        return Ok(None);
    }
    let wrong = |text: &str| Err(message(field, text, &[]));

    match field.kind {
        FieldKind::Text { max } => {
            let Some(text) = text else {
                return wrong("The :field must be text.");
            };
            if text.chars().count() > max {
                return Err(message(
                    field,
                    "The :field may not be longer than :max characters.",
                    &[("max", &max.to_string())],
                ));
            }
            if text.chars().any(char::is_control) {
                return wrong("The :field must be a single line of text.");
            }
            Ok(Some(Value::from(text)))
        }
        FieldKind::LongText { max } | FieldKind::Markdown { max } => {
            let Some(text) = text else {
                return wrong("The :field must be text.");
            };
            let text = text.replace("\r\n", "\n");
            if text.chars().count() > max {
                return Err(message(
                    field,
                    "The :field may not be longer than :max characters.",
                    &[("max", &max.to_string())],
                ));
            }
            if text.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
                return wrong("The :field contains characters that aren't text.");
            }
            Ok(Some(Value::from(text)))
        }
        FieldKind::Number { min, max } => {
            let number = match (value, text) {
                (Value::Number(number), _) => number.as_i64(),
                (_, Some(text)) => text.parse::<i64>().ok(),
                _ => None,
            };
            match number {
                Some(number) if (min..=max).contains(&number) => Ok(Some(Value::from(number))),
                _ => Err(message(
                    field,
                    "The :field must be a whole number from :min to :max.",
                    &[("min", &min.to_string()), ("max", &max.to_string())],
                )),
            }
        }
        FieldKind::Toggle => match (value, text) {
            (Value::Bool(true), _) | (_, Some("1" | "true")) => Ok(Some(Value::Bool(true))),
            (Value::Bool(false), _) | (_, Some("0" | "false")) => Ok(None),
            _ => wrong("The :field must be yes or no."),
        },
        FieldKind::Date => match text {
            Some(text) if text.parse::<Date>().is_ok() => Ok(Some(Value::from(text))),
            _ => wrong("The :field must be a date."),
        },
        FieldKind::DateTime => match text.and_then(wall_clock) {
            Some(text) => Ok(Some(Value::from(text))),
            None => wrong("The :field must be a date and a time."),
        },
        FieldKind::Choice { options } => match text {
            Some(text) if options.iter().any(|(option, _)| *option == text) => Ok(Some(Value::from(text))),
            _ => wrong("Choose one of the options for the :field."),
        },
        FieldKind::Media { many } | FieldKind::Reference { many, .. } => {
            let list = match value {
                Value::Array(items) => items.clone(),
                other => vec![other.clone()],
            };
            let mut ids: Vec<u64> = Vec::new();
            for item in &list {
                match item
                    .as_u64()
                    .or_else(|| item.as_str().and_then(|text| text.parse().ok()))
                {
                    Some(id) if !ids.contains(&id) => ids.push(id),
                    Some(_) => {}
                    None => return wrong("The :field must name items by their id."),
                }
            }
            match (ids.len(), many) {
                (0, _) => Ok(None),
                (1, false) => Ok(Some(Value::from(ids[0]))),
                (_, false) => wrong("The :field takes only one."),
                (count, true) if count > MANY => Err(message(
                    field,
                    "The :field takes at most :max.",
                    &[("max", &MANY.to_string())],
                )),
                (_, true) => Ok(Some(Value::from(ids))),
            }
        }
        FieldKind::Link => match text {
            Some(text) if is_link(text) => Ok(Some(Value::from(text))),
            _ => wrong("The :field must be an address starting with https://, http://, mailto: or /."),
        },
        FieldKind::Colour => match text {
            Some(text) if is_colour(text) => Ok(Some(Value::from(text.to_ascii_lowercase()))),
            _ => wrong("The :field must be a colour like #1e40af."),
        },
        FieldKind::Location => match location(value) {
            Ok(place) => Ok(place),
            Err(NotAPlace) => wrong("The :field must be a place with a latitude and a longitude."),
        },
        FieldKind::Phone => match text.and_then(|text| phones::accept(text, local)) {
            Some(number) => Ok(Some(Value::from(number))),
            None if local.country.is_none() => {
                wrong("The :field must be a phone number starting with + and the country code.")
            }
            None => wrong("The :field must be a phone number."),
        },
        FieldKind::Money => match money::accept(value) {
            Ok(amount) => Ok(amount),
            Err(money::NotMoney::Currency) => wrong("Choose the currency of the :field."),
            Err(money::NotMoney::Amount) => wrong("The :field must be an amount, such as 19.99."),
        },
        FieldKind::Address => match postal::accept(value) {
            Ok(address) => Ok(address),
            Err(NotAPlace) => wrong("The :field must be an address: a few short lines and a country's two letters."),
        },
        FieldKind::Hours => match opening_hours::accept(value) {
            Ok(hours) => Ok(hours),
            Err(_) => wrong("The :field must be opening times like 09:00 to 17:00 that don't overlap, and real dates."),
        },
        // Checked entry by entry in `check_field`.
        FieldKind::Group { .. } => wrong("The :field must be a list of entries."),
    }
}

/// `#rrggbb`.
/// `text` as `YYYY-MM-DDTHH:MM`, when it's a date and time: seconds, which some browsers send, are
/// dropped.
pub fn wall_clock(text: &str) -> Option<String> {
    let moment = text.parse::<laravel::time::civil::DateTime>().ok()?;
    (text.len() >= 16 && text.as_bytes()[10] == b'T').then(|| moment.strftime("%Y-%m-%dT%H:%M").to_string())
}

/// A value that isn't a place: coordinates missing or out of range, or text too long.
#[derive(Debug, PartialEq, Eq)]
pub struct NotAPlace;

/// A place as stored: `{lat, lng}` rounded to about 10 cm, with `name` (up to 200 characters) and
/// `address` (up to 300) when given. Nothing when every part is empty.
pub fn location(value: &Value) -> Result<Option<Value>, NotAPlace> {
    let Value::Object(place) = value else {
        return if value.is_null() || value.as_str() == Some("") {
            Ok(None)
        } else {
            Err(NotAPlace)
        };
    };
    let coordinate = |key: &str| match place.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if text.trim().is_empty() => Ok(None),
        Some(Value::Number(number)) => number.as_f64().map(Some).ok_or(NotAPlace),
        Some(Value::String(text)) => text.trim().parse::<f64>().map(Some).map_err(|_| NotAPlace),
        Some(_) => Err(NotAPlace),
    };
    let text = |key: &str, max: usize| match place.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => {
            let text = text.trim();
            match text.chars().count() {
                0 => Ok(None),
                count if count > max || text.chars().any(char::is_control) => Err(NotAPlace),
                _ => Ok(Some(text.to_owned())),
            }
        }
        Some(_) => Err(NotAPlace),
    };
    let (lat, lng) = (coordinate("lat")?, coordinate("lng")?);
    let (name, address) = (text("name", 200)?, text("address", 300)?);
    let (lat, lng) = match (lat, lng) {
        (None, None) if name.is_none() && address.is_none() => return Ok(None),
        (Some(lat), Some(lng)) if (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lng) => (lat, lng),
        _ => return Err(NotAPlace),
    };
    let round = |degrees: f64| (degrees * 1_000_000.0).round() / 1_000_000.0;
    let mut stored = serde_json::Map::new();
    stored.insert("lat".into(), Value::from(round(lat)));
    stored.insert("lng".into(), Value::from(round(lng)));
    if let Some(name) = name {
        stored.insert("name".into(), Value::from(name));
    }
    if let Some(address) = address {
        stored.insert("address".into(), Value::from(address));
    }
    Ok(Some(Value::Object(stored)))
}

pub fn is_colour(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// An address a link may point at: `https://`, `http://`, `mailto:` or a path on the site. Checked
/// again when shown, since a value may predate the field being a link.
pub fn is_link(text: &str) -> bool {
    let fits = text.len() <= 2000 && !text.chars().any(|c| c.is_whitespace() || c.is_control());
    let scheme = ["https://", "http://", "mailto:"].iter().any(|scheme| {
        text.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
            && text.len() > scheme.len()
    });
    // Browsers read `/\host` as `//host`: another site, not a path on this one.
    fits && (scheme || (text.starts_with('/') && !text.starts_with("//") && !text.starts_with("/\\")))
}

/// Whether the files and items a field names exist where the field allows them.
async fn exists(field: &Field, value: &Value, own_id: Option<u64>) -> laravel::Result<Result<(), String>> {
    let wanted = ids(value);
    match field.kind {
        FieldKind::Media { .. } => {
            let found = Media::in_library()
                .filter(Media::id.is_in(wanted.clone()))
                .count()
                .await?;
            Ok(match usize::try_from(found).unwrap_or_default() == wanted.len() {
                true => Ok(()),
                false => Err(message(
                    field,
                    "The :field names a file that isn't in the media library.",
                    &[],
                )),
            })
        }
        FieldKind::Reference { types, .. } => {
            if own_id.is_some_and(|id| wanted.contains(&id)) {
                return Ok(Err(message(field, "The :field can't name the item itself.", &[])));
            }
            let found = Page::on_site()
                .filter(Page::id.is_in(wanted.clone()) & Page::deleted_at.is_null())
                .get()
                .await?;
            let fits = found.len() == wanted.len()
                && found
                    .iter()
                    .all(|item| types.is_empty() || types.contains(&item.content_type.as_str()));
            Ok(match fits {
                true => Ok(()),
                false => Err(message(
                    field,
                    "The :field names something that can't be chosen here.",
                    &[],
                )),
            })
        }
        _ => Ok(Ok(())),
    }
}

/// What the admin form shows for the files and items a type's fields name, so it can draw them
/// before anything is searched for: names and thumbnails by media id, titles by item id.
#[derive(Debug, Default, Serialize, TS)]
#[ts(export, rename = "ContentFieldPreviews")]
pub struct Previews {
    pub media: BTreeMap<u64, MediaPreview>,
    pub items: BTreeMap<u64, ItemPreview>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct MediaPreview {
    pub name: String,
    /// `None` for documents.
    pub thumb: Option<String>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ItemPreview {
    pub title: String,
    pub content_type: String,
}

impl ContentType {
    pub async fn previews(&self, values: &BTreeMap<String, Value>) -> laravel::Result<Previews> {
        let (mut media, mut items) = (Vec::new(), Vec::new());
        for (field, value) in leaves(self.fields, values) {
            match field.kind {
                FieldKind::Media { .. } => media.extend(ids(value)),
                FieldKind::Reference { .. } => items.extend(ids(value)),
                _ => {}
            }
        }

        let mut previews = Previews::default();
        if !media.is_empty() {
            for file in Media::in_library().filter(Media::id.is_in(media)).get().await? {
                let thumb = file.is_image().then(|| file.urls().thumb);
                previews.media.insert(
                    file.id,
                    MediaPreview {
                        name: file.original_name,
                        thumb,
                    },
                );
            }
        }
        if !items.is_empty() {
            for item in Page::on_site().filter(Page::id.is_in(items)).get().await? {
                previews.items.insert(
                    item.id,
                    ItemPreview {
                        title: item.title,
                        content_type: item.content_type,
                    },
                );
            }
        }
        Ok(previews)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{NotAPlace, is_link, location};

    #[test]
    fn links_are_web_addresses_or_paths_on_this_site() {
        for good in ["https://example.com", "mailto:ada@example.com", "/about"] {
            assert!(is_link(good), "{good}");
        }
        for bad in [
            "javascript:alert(1)",
            "//evil.example",
            "/\\evil.example",
            "https://",
            "/a b",
        ] {
            assert!(!is_link(bad), "{bad}");
        }
    }

    #[test]
    fn a_place_needs_both_coordinates_in_range() {
        assert_eq!(
            location(&json!({ "lat": "52.3600001", "lng": 4.8852, "name": " Vondelpark ", "address": "" })),
            Ok(Some(json!({ "lat": 52.36, "lng": 4.8852, "name": "Vondelpark" })))
        );
        assert_eq!(location(&json!({ "lat": "", "lng": null, "name": "" })), Ok(None));
        assert_eq!(location(&json!(null)), Ok(None));
        for wrong in [
            json!({ "lat": 52.36 }),
            json!({ "name": "Somewhere" }),
            json!({ "lat": 91, "lng": 0 }),
            json!({ "lat": 0, "lng": -181 }),
            json!({ "lat": "north", "lng": 0 }),
            json!({ "lat": 0, "lng": 0, "name": "a".repeat(201) }),
            json!("52.36, 4.88"),
        ] {
            assert_eq!(location(&wrong), Err(NotAPlace), "{wrong}");
        }
    }
}
