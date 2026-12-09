//! Forms with live validation (Precognition): the rules live only in `NewSignup`, and the form
//! checks each field against them as it loses focus. Nothing is saved.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use cms_kernel::http::precognition::Form;

#[laravel::input]
#[validate(authenticated)]
pub struct NewSignup {
    #[validate(required, max_length(80))]
    name: String,

    #[validate(required, email, max_length(255))]
    email: String,

    #[validate(required, min_value(13), max_value(120))]
    age: Option<u32>,

    #[validate(one_of("starter", "team", "enterprise"))]
    plan: String,

    #[validate(accepted)]
    #[serde(default)]
    terms: bool,
}

pub async fn create() -> Page {
    inertia::render("admin/examples/Forms", props! {})
}

pub async fn store(Form(input): Form<NewSignup>) -> laravel::Result<Redirect> {
    inertia::flash(
        "toast",
        format!("{} <{}> passed every rule. Nothing was saved.", input.name, input.email),
    )?;

    Ok(redirect!(create))
}
