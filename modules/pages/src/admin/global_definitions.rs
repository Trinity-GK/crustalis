//! Admin → Content model → globals: defining the site's globals (`content_model.manage`). Their
//! values are edited under Admin → Globals (`admin::globals`). The work is in `support::globals`.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::ContentGlobal;
use crate::support::content_model::FieldDef;
use crate::support::content_types;
use crate::support::globals::{self, Definition};
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct GlobalInput {
    #[validate(required, max_length(40))]
    key: String,
    #[validate(required, max_length(60))]
    name: String,
    /// `Vec<FieldDef>`; its shape is checked by `definition`.
    fields: Vec<serde_json::Value>,
}

impl GlobalInput {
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
            name: self.name,
            fields,
        })
    }
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/content-model/GlobalForm",
        props! { "global" => None::<u64>, "definition" => None::<Definition>, "types" => types() },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<GlobalInput>,
) -> laravel::Result<Redirect> {
    globals::define(&user, &input.definition()?, None).await?;
    inertia::flash("toast", "Global added.")?;

    Ok(redirect!(super::content_models::index))
}

pub async fn edit(content_global: ContentGlobal) -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/content-model/GlobalForm",
        props! {
            "global" => content_global.id,
            "definition" => globals::definition(&content_global),
            "types" => types(),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    content_global: ContentGlobal,
    Form(input): Form<GlobalInput>,
) -> laravel::Result<Redirect> {
    globals::define(&user, &input.definition()?, Some(content_global)).await?;
    inertia::flash("toast", "Global saved.")?;

    Ok(redirect!(super::content_models::index))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    content_global: ContentGlobal,
) -> laravel::Result<Redirect> {
    globals::remove(&user, content_global).await?;
    inertia::flash("toast", "Global removed.")?;

    Ok(redirect!(super::content_models::index))
}

/// `(key, plural)` of the types a reference field may point to.
fn types() -> Vec<(&'static str, &'static str)> {
    content_types::all()
        .into_iter()
        .map(|kind| (kind.key, kind.plural))
        .collect()
}
