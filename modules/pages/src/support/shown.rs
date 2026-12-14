//! A content type's own fields as the site shows them: Markdown as safe HTML, choices by their
//! label, files and items looked up. Pages, entries and globals use it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::hooks::Crumb;
use crate::models::Page as CmsPage;
use crate::support::content_types::{self, FieldKind};
use crate::support::local::{self, Local};
use crate::support::{markdown, money, opening_hours, phones, postal};

/// One of a type's own fields as the site shows it. `value` depends on `kind`: text for `text`,
/// `long_text`, `date` (formatted in the reader's language), `link` and `colour`; sanitized HTML
/// for `markdown`; the option's label for `choice`; a number; `true` for `toggle` (a "no" isn't
/// shown); a list of `ShownFile` for `media` and of `PageCrumb` (live items only) for `reference`;
/// and an object for `location`, `phone` (`{number, text}`), `money` (`{amount, currency, digits}`),
/// `address` (`{lines, country, lat, lng}`) and `hours` (`{open, changes, today, week, exceptions}`).
#[derive(Serialize, Deserialize, TS)]
#[ts(export, rename = "ShownField")]
pub struct ShownField {
    pub key: String,
    pub label: String,
    pub kind: String,
    #[ts(type = "unknown")]
    pub value: serde_json::Value,
}

/// A media-library file in a field, as the site shows it.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct ShownFile {
    name: String,
    url: String,
    alt: String,
    /// `None` for documents, which are linked rather than shown.
    sources: Option<cms_module_media::models::ImageSources>,
}

/// `values` as the site shows them, field by field in `fields`' order: Markdown as safe HTML,
/// choices by their label, files and items looked up. Fields with nothing to show are left out.
pub async fn shown(
    fields: &'static [content_types::Field],
    values: &std::collections::BTreeMap<String, serde_json::Value>,
) -> laravel::Result<Vec<ShownField>> {
    let mut shown = Vec::new();
    let local = local::local().await?;

    for field in fields {
        let Some(value) = values.get(field.key) else { continue };
        let shown_value = match field.kind {
            FieldKind::Group { fields, .. } => shown_group(fields, value, &local).await?,
            _ => shown_value(field, value, &local).await?,
        };
        if let Some((name, value)) = shown_value {
            shown.push(ShownField {
                key: field.key.to_owned(),
                label: field.label.to_owned(),
                kind: name.to_owned(),
                value,
            });
        }
    }
    Ok(shown)
}

/// A group's entries, each as the list of its fields that have something to show; `None` when no
/// entry has.
async fn shown_group(
    fields: &'static [content_types::Field],
    value: &serde_json::Value,
    local: &Local,
) -> laravel::Result<Option<(&'static str, serde_json::Value)>> {
    let mut rows = Vec::new();
    for row in value.as_array().into_iter().flatten().filter_map(|row| row.as_object()) {
        let mut shown = Vec::new();
        for field in fields {
            let Some(value) = row.get(field.key) else { continue };
            if let Some((name, value)) = shown_value(field, value, local).await? {
                shown.push(ShownField {
                    key: field.key.to_owned(),
                    label: field.label.to_owned(),
                    kind: name.to_owned(),
                    value,
                });
            }
        }
        if !shown.is_empty() {
            rows.push(shown);
        }
    }
    Ok((!rows.is_empty())
        .then(|| serde_json::to_value(rows))
        .transpose()?
        .map(|rows| ("group", rows)))
}

/// One value as the site shows it, by its field's kind; `None` when there's nothing to show.
async fn shown_value(
    field: &content_types::Field,
    value: &serde_json::Value,
    local: &Local,
) -> laravel::Result<Option<(&'static str, serde_json::Value)>> {
    let (name, value) = match field.kind {
        FieldKind::Markdown { .. } => (
            "markdown",
            value.as_str().map(|text| markdown::to_safe_html(text).into()),
        ),
        FieldKind::Choice { options } => (
            "choice",
            options
                .iter()
                .find(|(option, _)| Some(*option) == value.as_str())
                .map(|(_, label)| cms_kernel::support::i18n::trans(label).into()),
        ),
        FieldKind::Toggle => (
            "toggle",
            (value == &serde_json::Value::Bool(true)).then_some(value.clone()),
        ),
        FieldKind::Number { .. } => ("number", value.is_i64().then_some(value.clone())),
        FieldKind::Media { .. } => ("media", shown_files(&content_types::ids(value)).await?),
        FieldKind::Reference { .. } => ("reference", shown_items(&content_types::ids(value)).await?),
        FieldKind::Text { .. } => ("text", value.is_string().then_some(value.clone())),
        FieldKind::LongText { .. } => ("long_text", value.is_string().then_some(value.clone())),
        FieldKind::Date => ("date", value.is_string().then_some(value.clone())),
        FieldKind::DateTime => ("date_time", value.is_string().then_some(value.clone())),
        FieldKind::Link => (
            "link",
            value
                .as_str()
                .filter(|text| content_types::is_link(text))
                .map(Into::into),
        ),
        FieldKind::Colour => (
            "colour",
            value
                .as_str()
                .filter(|text| content_types::is_colour(text))
                .map(Into::into),
        ),
        FieldKind::Location => ("location", content_types::location(value).ok().flatten()),
        FieldKind::Phone => ("phone", value.as_str().and_then(|number| phones::shown(number, local))),
        FieldKind::Money => ("money", money::shown(value)),
        FieldKind::Address => ("address", postal::shown(value, local)),
        FieldKind::Hours => (
            "hours",
            opening_hours::shown(value, &local.zone, laravel::now().timestamp()),
        ),
        // Groups don't nest; a group is shown by `shown_group`.
        FieldKind::Group { .. } => ("group", None),
    };
    Ok(value.map(|value| (name, value)))
}

/// The files, in the order the field lists them; `None` when none of them is left.
async fn shown_files(ids: &[u64]) -> laravel::Result<Option<serde_json::Value>> {
    let files = cms_module_media::models::Media::in_library()
        .filter(cms_module_media::models::Media::id.is_in(ids.to_vec()))
        .get()
        .await?;
    let shown: Vec<ShownFile> = ids
        .iter()
        .filter_map(|id| files.iter().find(|file| file.id == *id))
        .map(|file| ShownFile {
            name: file.original_name.clone(),
            url: file.urls().original,
            alt: file.alt.clone().unwrap_or_default(),
            sources: file.sources(1200),
        })
        .collect();
    Ok((!shown.is_empty()).then(|| serde_json::to_value(shown)).transpose()?)
}

/// The live items, in the order the field lists them, as links; `None` when none is live.
async fn shown_items(ids: &[u64]) -> laravel::Result<Option<serde_json::Value>> {
    let items = CmsPage::live().filter(CmsPage::id.is_in(ids.to_vec())).get().await?;
    let shown: Vec<Crumb> = ids
        .iter()
        .filter_map(|id| items.iter().find(|item| item.id == *id))
        .map(|item| Crumb {
            title: item.title.clone(),
            url: item.url_in("", item.address()),
        })
        .collect();
    Ok((!shown.is_empty()).then(|| serde_json::to_value(shown)).transpose()?)
}
