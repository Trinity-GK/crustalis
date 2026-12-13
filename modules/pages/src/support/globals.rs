//! Globals: a single set of field values per site, for things every page may show, such as the
//! company's address, opening hours or the footer text. People who hold `content_model.manage`
//! define them in Admin → Content model; people who hold `globals.edit` fill them in under
//! Admin → Globals. The site gets every global's values as the shared `globals` prop.
//!
//! A global's fields use the same kinds, limits and checks as a defined content type's
//! (`content_model::FieldDef`), and its values are checked and shown like an item's fields.

use std::collections::{BTreeMap, BTreeSet};

use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::models::ContentGlobal;
use crate::support::content_model::{self, FieldDef, MAX_FIELDS};
use crate::support::content_types::{self, ContentType};
use cms_kernel::models::User;

/// A global's definition as submitted in the admin or by an AI tool.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "GlobalDefinition")]
pub struct Definition {
    pub key: String,
    pub name: String,
    pub fields: Vec<FieldDef>,
}

/// A row's definition, for the form and the AI tools.
pub fn definition(row: &ContentGlobal) -> Definition {
    Definition {
        key: row.key.clone(),
        name: row.name.clone(),
        fields: serde_json::from_str(&row.fields).unwrap_or_default(),
    }
}

/// The schema its values are checked and shown with.
pub fn schema(row: &ContentGlobal) -> &'static ContentType {
    content_model::schema(&row.key, &row.name, &definition(row).fields)
}

/// Checks a definition before it's stored; `existing` is the row it replaces, whose key is fixed.
pub async fn check(definition: &Definition, existing: Option<&ContentGlobal>) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();

    match existing {
        Some(row) if row.key != definition.key => {
            errors.add("key", "A global's key can't change.");
        }
        Some(_) => {}
        None if !content_model::is_key(&definition.key, 2) => {
            errors.add(
                "key",
                "Use 2 to 40 lowercase letters, digits and underscores, starting with a letter.",
            );
        }
        None if ContentGlobal::on_site()
            .filter(ContentGlobal::key.eq(&definition.key))
            .count()
            .await?
            > 0 =>
        {
            errors.add("key", "Another global already uses this key.");
        }
        None => {}
    }
    if !content_model::is_label(&definition.name, 60) {
        errors.add("name", "Use 1 to 60 characters on one line.");
    }
    if definition.fields.is_empty() {
        errors.add("fields", "Give the global at least one field.");
    }

    let type_keys: BTreeSet<&str> = content_types::all().into_iter().map(|kind| kind.key).collect();
    content_model::check_fields(&definition.fields, "fields", MAX_FIELDS, true, &type_keys, &mut errors);

    match errors.is_empty() {
        true => Ok(()),
        false => Err(errors.into()),
    }
}

/// Adds a global, or replaces the definition of `existing`, once `definition` checks out. Values
/// it already has are kept; those that no longer fit aren't shown until they're saved again.
pub async fn define(
    user: &User,
    definition: &Definition,
    existing: Option<ContentGlobal>,
) -> laravel::Result<ContentGlobal> {
    use laravel::model::{create, update};

    check(definition, existing.as_ref()).await?;
    let fields = serde_json::to_string(&definition.fields)?;
    let name = definition.name.trim();

    let (row, action, text) = match existing {
        Some(mut row) => {
            update!(row {
                name: name,
                fields: &fields
            })
            .await?;
            (row, "global.updated", format!("Changed the global {name}"))
        }
        None => {
            let row = create!(ContentGlobal {
                key: &definition.key,
                name: name,
                fields: &fields,
            })
            .await?;
            (row, "global.created", format!("Added the global {name}"))
        }
    };

    record(user, row.id, action, text).await;
    cms_kernel::support::content_cache::changed().await?;
    Ok(row)
}

/// Removes a global and its values.
pub async fn remove(user: &User, row: ContentGlobal) -> laravel::Result<()> {
    let (id, text) = (row.id, format!("Removed the global {}", row.name));
    row.delete().await?;

    record(user, id, "global.deleted", text).await;
    cms_kernel::support::content_cache::changed().await?;
    Ok(())
}

/// The values it holds that its fields still name: the original's, or `locale`'s own text fields
/// for another language.
pub fn values(row: &ContentGlobal, locale: Option<&str>) -> BTreeMap<String, Value> {
    let kind = schema(row);
    let stored: BTreeMap<String, Value> = match locale {
        None => row
            .values
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default(),
        Some(locale) => translations(row).remove(locale).unwrap_or_default(),
    };
    stored
        .into_iter()
        .filter(|(key, _)| match locale {
            None => kind.fields.iter().any(|field| field.key == key),
            Some(_) => kind.translatable().any(|field| field.key == key),
        })
        .collect()
}

fn translations(row: &ContentGlobal) -> BTreeMap<String, BTreeMap<String, Value>> {
    row.translations
        .as_deref()
        .and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or_default()
}

/// What visitors in `locale` see: the original's values, with that language's text fields in
/// place of the original's where it has them.
pub fn values_in(row: &ContentGlobal, locale: &str) -> BTreeMap<String, Value> {
    let mut shown = values(row, None);
    if locale != cms_kernel::support::i18n::locales().content_default() {
        shown.extend(values(row, Some(locale)));
    }
    shown
}

/// Saves a global's values: all of them, or with `locale` (another of the site's languages) that
/// language's own text fields, which are all optional. Checked like an item's fields.
pub async fn save(
    user: &User,
    mut row: ContentGlobal,
    locale: Option<&str>,
    input: &Map<String, Value>,
) -> laravel::Result<ContentGlobal> {
    use laravel::model::update;

    let kind = schema(&row);
    match locale {
        None => {
            let values = kind.check(input, None).await?;
            update!(row { values: values }).await?;
        }
        Some(locale) => {
            let languages = cms_kernel::support::i18n::locales();
            if locale == languages.content_default() || !languages.is_supported(locale) {
                laravel::validation::invalid!(locale => "Choose another of the site's languages.");
            }
            let checked = kind.check_translation(input, 0).await?;
            let mut all = translations(&row);
            match checked.as_deref().map(serde_json::from_str::<BTreeMap<String, Value>>) {
                Some(Ok(values)) => all.insert(locale.to_owned(), values),
                _ => all.remove(locale),
            };
            let translations = (!all.is_empty()).then(|| serde_json::to_string(&all)).transpose()?;
            update!(row {
                translations: translations
            })
            .await?;
        }
    }

    let text = match locale {
        None => format!("Edited the global {}", row.name),
        Some(locale) => format!("Edited the global {} in {locale}", row.name),
    };
    record(user, row.id, "global.saved", text).await;
    cms_kernel::support::content_cache::changed().await?;
    Ok(row)
}

async fn record(user: &User, id: u64, action: &'static str, text: String) {
    cms_kernel::support::audit::Entry::new(action, text)
        .by(user.id)
        .on("global", id)
        .record()
        .await;
}

/// Every global of the current site, as the site shows it in `locale`: `{key: {field: value}}`,
/// each value as an item's field is shown (Markdown as safe HTML, a choice by its label, files and
/// items looked up) and a group as a list of `{field: value}` entries. Cached with the content.
pub async fn shown(locale: &str) -> laravel::Result<BTreeMap<String, Map<String, Value>>> {
    cms_kernel::support::content_cache::remember(&format!("globals:{locale}"), || async move {
        let mut shown = BTreeMap::new();
        for row in ContentGlobal::on_site().order_by(ContentGlobal::key).get().await? {
            let kind = schema(&row);
            let mut fields = Map::new();
            for field in crate::support::shown::shown(kind.fields, &values_in(&row, locale)).await? {
                let value = match field.kind.as_str() {
                    "group" => entries(field.value),
                    _ => field.value,
                };
                fields.insert(field.key, value);
            }
            shown.insert(row.key, fields);
        }
        Ok(shown)
    })
    .await
}

/// A shown group's entries, each a list of shown fields, as `{field: value}` objects.
fn entries(rows: Value) -> Value {
    let Value::Array(rows) = rows else {
        return Value::Array(Vec::new());
    };
    rows.into_iter()
        .map(|row| {
            let fields: Vec<crate::support::shown::ShownField> = serde_json::from_value(row).unwrap_or_default();
            Value::Object(fields.into_iter().map(|field| (field.key, field.value)).collect())
        })
        .collect()
}
