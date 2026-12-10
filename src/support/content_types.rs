//! Content types: pages, posts, and whatever else the site publishes. Types are declared here in
//! code, never by admins, and every item is stored as a `Page` row so it shares revisions,
//! translations, tags, redirects, search and feeds (see `docs/content-types.md`).

use std::collections::BTreeMap;

use laravel::time::civil::Date;
use laravel::validation::InvalidInput;
use serde::Serialize;
use ts_rs::TS;

use crate::models::role::Permission;
use crate::models::{Page, User, page_path};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ContentFieldKind")]
pub enum FieldKind {
    /// One line of plain text, at most `max` characters.
    Text { max: usize },
    /// A calendar day, `YYYY-MM-DD`.
    Date,
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "ContentField")]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: FieldKind,
    pub required: bool,
}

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
}

pub const PAGE: ContentType = ContentType {
    key: "page",
    singular: "Page",
    plural: "Pages",
    prefix: "pages",
    icon: "i-lucide-file-text",
    permissions: [
        Permission::PagesView,
        Permission::PagesCreate,
        Permission::PagesEdit,
        Permission::PagesPublish,
        Permission::PagesDelete,
    ],
    fields: &[],
};

pub const POST: ContentType = ContentType {
    key: "post",
    singular: "Post",
    plural: "Posts",
    prefix: "blog",
    icon: "i-lucide-newspaper",
    permissions: [
        Permission::PostsView,
        Permission::PostsCreate,
        Permission::PostsEdit,
        Permission::PostsPublish,
        Permission::PostsDelete,
    ],
    fields: &[
        Field {
            key: "byline",
            label: "Byline",
            kind: FieldKind::Text { max: 120 },
            required: false,
        },
        Field {
            key: "reviewed_on",
            label: "Last reviewed",
            kind: FieldKind::Date,
            required: false,
        },
    ],
};

/// The core's own types. Modules add theirs with `Module::content_types`.
pub const CORE: [&ContentType; 2] = [&PAGE, &POST];

/// The core's own types, as before modules could add theirs (1.2 and earlier).
#[deprecated(since = "1.3.0", note = "use `all()`, which includes modules' types, or `CORE`")]
pub const ALL: [&ContentType; 2] = CORE;

/// Every type the site serves: the core's, then each switched-on module's.
pub fn all() -> Vec<&'static ContentType> {
    CORE.into_iter().chain(from_modules()).collect()
}

/// The switched-on modules' types, which the kernel gives their site addresses and sidebar entries.
pub fn from_modules() -> Vec<&'static ContentType> {
    crate::modules::enabled(&laravel::config())
        .into_iter()
        .flat_map(|module| module.content_types().iter())
        .collect()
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

/// The type of a stored item; rows from before types existed are pages. A switched-off module's
/// items keep their type (and so stay off the site) rather than turning into pages.
pub fn of(page: &Page) -> &'static ContentType {
    CORE.into_iter()
        .chain(
            crate::modules::installed()
                .iter()
                .flat_map(|module| module.content_types().iter()),
        )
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
        }
    }

    pub const fn fields(mut self, fields: &'static [Field]) -> Self {
        self.fields = fields;
        self
    }

    pub fn permission(&self, action: Action) -> Permission {
        self.permissions[action as usize]
    }

    pub async fn allows(&self, user: &User, action: Action) -> laravel::Result<bool> {
        user.can_do(self.permission(action)).await
    }

    /// `/{prefix}/{address}` in the default language, `/{locale}/{prefix}/{address}` in the others.
    pub fn path(&self, locale: &str, address: &str) -> String {
        if self.prefix == PAGE.prefix {
            return page_path(locale, address);
        }

        let default = crate::support::i18n::locales().content_default();
        match locale.is_empty() || locale == default {
            true => format!("/{}/{address}", self.prefix),
            false => format!("/{locale}/{}/{address}", self.prefix),
        }
    }

    /// Checks submitted field values against this type's schema and returns them as the JSON
    /// stored in `pages.fields`. Unknown keys are refused rather than kept: nothing the schema
    /// doesn't name is ever stored or rendered.
    pub fn check(&self, input: &BTreeMap<String, Option<String>>) -> Result<Option<String>, InvalidInput> {
        let mut errors = InvalidInput::new();
        let mut values = BTreeMap::new();

        for key in input.keys() {
            if !self.fields.iter().any(|field| field.key == key) {
                errors.add(format!("fields.{key}"), "This field is not part of this content type.");
            }
        }

        for field in self.fields {
            let name = format!("fields.{}", field.key);
            let value = input
                .get(field.key)
                .and_then(Option::as_deref)
                .map(str::trim)
                .unwrap_or_default();

            if value.is_empty() {
                if field.required {
                    errors.add(name, format!("The {} field is required.", field.label.to_lowercase()));
                }
                continue;
            }

            match field.kind {
                FieldKind::Text { max } if value.chars().count() > max => {
                    errors.add(
                        name,
                        format!(
                            "The {} may not be longer than {max} characters.",
                            field.label.to_lowercase()
                        ),
                    );
                }
                FieldKind::Text { .. } if value.chars().any(char::is_control) => {
                    errors.add(
                        name,
                        format!("The {} must be a single line of text.", field.label.to_lowercase()),
                    );
                }
                FieldKind::Date if value.parse::<Date>().is_err() => {
                    errors.add(name, format!("The {} must be a date.", field.label.to_lowercase()));
                }
                _ => {
                    values.insert(field.key, value.to_owned());
                }
            }
        }

        if !errors.is_empty() {
            return Err(errors);
        }

        Ok((!values.is_empty()).then(|| serde_json::to_string(&values).unwrap_or_default()))
    }

    /// The stored field values this type still knows about, by key.
    pub fn values(&self, page: &Page) -> BTreeMap<String, String> {
        let stored: BTreeMap<String, String> = page
            .fields
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default();

        stored
            .into_iter()
            .filter(|(key, _)| self.fields.iter().any(|field| field.key == key))
            .collect()
    }
}
