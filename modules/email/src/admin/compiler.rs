//! Admin → Email → MJML compiler, for the whole installation: the built-in `mrml`, or the official
//! MJML API, which supports every MJML component but receives each template's source to compile.
//! The secret is stored encrypted and never sent back to the browser; saving checks it with the API.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::compiler::{Answer, through_api};
use crate::models::CompilerSettings;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

pub async fn edit() -> laravel::Result<Page> {
    let settings = CompilerSettings::current().await?;

    Ok(inertia::render(
        "admin/email/Compiler",
        props! {
            "settings" => json!({
                "compiler": settings.as_ref().map_or("builtin", |settings| settings.compiler.as_str()),
                "apiAppId": settings.as_ref().map(|settings| settings.api_app_id.clone()).unwrap_or_default(),
                "hasSecret": settings.as_ref().is_some_and(|settings| settings.api_secret.is_some()),
            }),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CompilerInput {
    #[validate(required, one_of("builtin", "api"))]
    compiler: String,
    #[validate(max_length(100))]
    api_app_id: Option<String>,
    /// Empty keeps the saved one.
    #[validate(max_length(200))]
    api_secret: Option<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<CompilerInput>,
) -> laravel::Result<Redirect> {
    let current = CompilerSettings::current().await?;
    let app_id = input.api_app_id.as_deref().unwrap_or_default().trim().to_owned();
    let secret = match input
        .api_secret
        .as_deref()
        .map(str::trim)
        .filter(|secret| !secret.is_empty())
    {
        Some(secret) => Some(secret.to_owned()),
        None => current
            .as_ref()
            .and_then(|current| current.api_secret.clone())
            .map(|secret| secret.into_inner()),
    };

    if input.compiler == "api" {
        if app_id.is_empty() {
            invalid!(api_app_id => "Enter the application id from your MJML API account.");
        }
        let Some(secret) = secret.as_deref() else {
            invalid!(api_secret => "Enter the secret key from your MJML API account.");
        };
        match through_api("<mjml><mj-body></mj-body></mjml>", &app_id, secret).await {
            Answer::Html(_) => {}
            Answer::Refused(problem) => invalid!(api_secret => problem.message),
            Answer::Unreachable(_) => invalid!(api_app_id => "The MJML API didn't answer. Try again in a moment."),
        }
    }

    match current {
        Some(mut current) => {
            update!(current {
                compiler: input.compiler.as_str(),
                api_app_id: app_id,
                api_secret: secret,
            })
            .await?;
        }
        None => {
            create!(CompilerSettings {
                compiler: input.compiler.as_str(),
                api_app_id: app_id,
                api_secret: secret,
            })
            .await?;
        }
    }

    Entry::new("email.compiler_updated", "Changed the MJML compiler")
        .by(user.id)
        .record()
        .await;
    inertia::flash("toast", "MJML compiler saved.")?;

    Ok(Redirect::back())
}
