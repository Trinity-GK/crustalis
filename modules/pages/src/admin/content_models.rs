//! Admin → Content model: the content types this site defines (`content_model.manage`). The work is
//! in `support::content_model`, which the AI tools share.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use ts_rs::TS;

use crate::models::{ContentGlobal, ContentModel};
use crate::support::content_model::{self, Definition, FieldDef, ICONS};
use crate::support::content_types;
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct DefinitionInput {
    #[validate(required, max_length(40))]
    key: String,
    #[validate(required, max_length(60))]
    singular: String,
    #[validate(required, max_length(60))]
    plural: String,
    #[validate(required, max_length(40))]
    prefix: String,
    #[validate(required, max_length(60))]
    icon: String,
    /// `Vec<FieldDef>`; its shape is checked by `definition`.
    fields: Vec<serde_json::Value>,
}

impl DefinitionInput {
    fn definition(self) -> laravel::Result<Definition> {
        let mut fields = Vec::new();
        for (index, field) in self.fields.into_iter().enumerate() {
            match serde_json::from_value::<FieldDef>(field) {
                Ok(field) => fields.push(field),
                Err(_) => invalid!(format!("fields.{index}.kind") => "This field's settings aren't complete."),
            }
        }
        Ok(Definition {
            key: self.key,
            singular: self.singular,
            plural: self.plural,
            prefix: self.prefix,
            icon: self.icon,
            fields,
        })
    }
}

/// A defined type in the list.
#[derive(Serialize, TS)]
#[ts(export, rename = "DefinedType")]
pub struct Listed {
    id: u64,
    key: String,
    plural: String,
    prefix: String,
    icon: String,
    fields: usize,
    items: u64,
}

/// What the form offers: the icons, and the types a reference field may point to.
#[derive(Serialize, TS)]
#[ts(export, rename = "ContentModelChoices")]
pub struct Choices {
    icons: Vec<&'static str>,
    /// `(key, plural)` of every type on this site.
    types: Vec<(&'static str, &'static str)>,
}

pub async fn index() -> laravel::Result<Page> {
    let mut listed = Vec::new();
    for row in ContentModel::on_site().order_by(ContentModel::plural).get().await? {
        let fields = content_model::definition(&row).fields.len();
        listed.push(Listed {
            id: row.id,
            items: ContentModel::item_count(&row.key).await?,
            key: row.key,
            plural: row.plural,
            prefix: row.prefix,
            icon: row.icon,
            fields,
        });
    }

    let globals: Vec<serde_json::Value> = ContentGlobal::on_site()
        .order_by(ContentGlobal::name)
        .get()
        .await?
        .into_iter()
        .map(|row| {
            let fields = crate::support::globals::definition(&row).fields.len();
            serde_json::json!({ "id": row.id, "key": row.key, "name": row.name, "fields": fields })
        })
        .collect();

    Ok(inertia::render(
        "admin/content-model/Index",
        props! { "types" => listed, "definedGlobals" => globals },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/content-model/Form",
        props! { "contentModel" => None::<u64>, "definition" => None::<Definition>, "hasItems" => false, "choices" => choices() },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<DefinitionInput>,
) -> laravel::Result<Redirect> {
    content_model::define(&user, &input.definition()?, None).await?;
    inertia::flash("toast", "Content type added.")?;

    Ok(redirect!(index))
}

pub async fn edit(content_model: ContentModel) -> laravel::Result<Page> {
    let has_items = ContentModel::item_count(&content_model.key).await? > 0;

    Ok(inertia::render(
        "admin/content-model/Form",
        props! {
            "contentModel" => content_model.id,
            "definition" => content_model::definition(&content_model),
            "hasItems" => has_items,
            "choices" => choices(),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    content_model: ContentModel,
    Form(input): Form<DefinitionInput>,
) -> laravel::Result<Redirect> {
    content_model::define(&user, &input.definition()?, Some(content_model)).await?;
    inertia::flash("toast", "Content type saved.")?;

    Ok(redirect!(index))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    content_model: ContentModel,
) -> laravel::Result<Redirect> {
    content_model::remove(&user, content_model).await?;
    inertia::flash("toast", "Content type removed.")?;

    Ok(redirect!(index))
}

fn choices() -> Choices {
    Choices {
        icons: ICONS.to_vec(),
        types: content_types::all()
            .into_iter()
            .map(|kind| (kind.key, kind.plural))
            .collect(),
    }
}
