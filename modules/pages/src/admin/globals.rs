//! Admin → Globals: filling in the site's globals (`globals.edit`), in the original language and,
//! for their text fields, in each other one. Their definitions are in Admin → Content model.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::models::ContentGlobal;
use crate::support::globals;
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;

/// A global in the list.
#[derive(Serialize, TS)]
#[ts(export, rename = "GlobalSummary")]
pub struct Listed {
    id: u64,
    key: String,
    name: String,
    fields: usize,
    filled: usize,
}

#[laravel::query]
pub struct LanguageQuery {
    /// Another of the site's languages, to edit its text fields; the original when left out.
    locale: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ValuesInput {
    /// Another of the site's languages; the original when left out.
    locale: Option<String>,
    /// `{field: value}`, checked against the global's fields.
    fields: serde_json::Map<String, serde_json::Value>,
}

pub async fn index() -> laravel::Result<Page> {
    let mut listed = Vec::new();
    for row in ContentGlobal::on_site().order_by(ContentGlobal::name).get().await? {
        listed.push(Listed {
            id: row.id,
            fields: globals::definition(&row).fields.len(),
            filled: globals::values(&row, None).len(),
            key: row.key,
            name: row.name,
        });
    }

    Ok(inertia::render(
        "admin/globals/Index",
        props! { "definedGlobals" => listed },
    ))
}

pub async fn edit(content_global: ContentGlobal, Query(query): Query<LanguageQuery>) -> laravel::Result<Page> {
    let languages = cms_kernel::support::i18n::locales();
    let locale = query
        .locale
        .filter(|locale| languages.is_supported(locale) && *locale != languages.content_default());
    let kind = globals::schema(&content_global);
    let values = globals::values(&content_global, locale.as_deref());
    let previews = kind.previews(&globals::values(&content_global, None)).await?;

    Ok(inertia::render(
        "admin/globals/Form",
        props! {
            "global" => serde_json::json!({ "id": content_global.id, "key": content_global.key, "name": content_global.name }),
            "fields" => kind.fields,
            "translatable" => kind.translatable().map(|field| field.key).collect::<Vec<_>>(),
            "values" => values,
            "original" => globals::values(&content_global, None),
            "previews" => previews,
            "language" => locale,
            "languages" => super::pages::languages(),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    content_global: ContentGlobal,
    Form(input): Form<ValuesInput>,
) -> laravel::Result<Redirect> {
    let locale = input.locale.filter(|locale| !locale.is_empty());
    let row = globals::save(&user, content_global, locale.as_deref(), &input.fields).await?;
    inertia::flash("toast", "Saved.")?;

    Ok(match locale {
        Some(locale) => Redirect::to(format!("/admin/globals/{}/edit?locale={locale}", row.id)),
        None => Redirect::to(format!("/admin/globals/{}/edit", row.id)),
    })
}
