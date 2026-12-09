//! Fields a module adds to pages: declared with [`Module::page_fields`](super::Module::page_fields),
//! edited in a section of the page form under the module's name, and stored per page in
//! `page_fields`. A module reads a page's values with [`of`]:
//!
//! ```ignore
//! let fields = crate::modules::page_fields::of(page.id, "reviews").await?;
//! let show_stars = fields.toggle("show_stars");
//! ```
//!
//! Values of a module that's no longer installed, or of a field it no longer declares, stay in the
//! table but are never read.

use std::collections::BTreeMap;

use laravel::db::{self, values};
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use super::settings::{ModuleSettings, SettingField};
use super::{Module, installed, title};

/// One module's section of the page form.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PageFieldSection {
    pub module: String,
    pub title: String,
    pub fields: Vec<SettingField>,
}

/// What a module stores for a page: its name, the field's key and the accepted value.
pub type Accepted = Vec<(&'static str, &'static str, String)>;

fn with_fields() -> impl Iterator<Item = &'static dyn Module> {
    installed()
        .iter()
        .copied()
        .filter(|module| !module.page_fields().is_empty())
}

/// The form's sections, one per installed module with page fields.
pub fn sections() -> Vec<PageFieldSection> {
    with_fields()
        .map(|module| PageFieldSection {
            module: module.name().to_owned(),
            title: title(module.name()),
            fields: module.page_fields().iter().map(|field| field.field()).collect(),
        })
        .collect()
}

/// Checks what the form sent, `{ module: { key: value } }`, against what the modules declare.
/// A module or field left out of `sent` keeps its saved value (API clients and forms opened
/// before a module added a field send none); anything else is ignored. Errors are keyed
/// `fields.<module>.<key>`.
pub fn accept(sent: &Map<String, Value>) -> Result<Accepted, InvalidInput> {
    let mut accepted = Vec::new();
    let mut errors = InvalidInput::new();

    for module in with_fields() {
        let Some(values) = sent.get(module.name()) else {
            continue;
        };
        let Some(values) = values.as_object() else {
            errors.add(format!("fields.{}", module.name()), "This must be a group of fields.");
            continue;
        };
        for field in module.page_fields() {
            let Some(value) = values.get(field.key) else {
                continue;
            };
            match field.accept(value) {
                Ok(value) => accepted.push((module.name(), field.key, value)),
                Err(message) => {
                    errors.add(format!("fields.{}.{}", module.name(), field.key), message);
                }
            }
        }
    }

    match errors.is_empty() {
        true => Ok(accepted),
        false => Err(errors),
    }
}

/// Saves accepted values for the page `page_id`.
pub async fn save(page_id: u64, accepted: &Accepted) -> laravel::Result<()> {
    for (module, key, value) in accepted {
        db::table("page_fields")
            .upsert(
                values! { page_id: page_id, module: *module, key: *key, value: value.as_str() },
                ["page_id", "module", "key"],
                ["value"],
            )
            .await?;
    }

    Ok(())
}

#[derive(db::FromRow)]
struct Row {
    module: String,
    key: String,
    value: String,
}

/// Every installed module's fields for the page `page_id`, with defaults for what isn't saved.
pub async fn all(page_id: u64) -> laravel::Result<BTreeMap<&'static str, ModuleSettings>> {
    let rows: Vec<Row> = db::table("page_fields")
        .filter(db::col("page_id").eq(page_id))
        .get()
        .await?;

    Ok(with_fields()
        .map(|module| {
            let stored = rows
                .iter()
                .filter(|row| row.module == module.name())
                .map(|row| (row.key.as_str(), row.value.clone()));
            (module.name(), ModuleSettings::new(module.page_fields(), stored))
        })
        .collect())
}

/// The fields `module` declares, for the page `page_id`. An unknown module has none.
pub async fn of(page_id: u64, module: &str) -> laravel::Result<ModuleSettings> {
    let mut all = all(page_id).await?;
    Ok(all
        .remove(module)
        .unwrap_or_else(|| ModuleSettings::new(&[], std::iter::empty())))
}

/// `{ module: { key: value } }` for the page form and the site.
pub async fn json(page_id: u64) -> laravel::Result<Map<String, Value>> {
    Ok(all(page_id)
        .await?
        .into_iter()
        .map(|(module, fields)| (module.to_owned(), Value::Object(fields.json())))
        .collect())
}
