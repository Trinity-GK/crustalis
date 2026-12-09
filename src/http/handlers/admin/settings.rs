use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use serde_json::json;

use crate::http::precognition::Form;
use crate::models::{Permission, User};
use crate::support::audit::Entry;
use crate::support::fonts;
use crate::support::settings::{self, SiteSettings};

#[laravel::input]
#[validate(authenticated)]
pub struct SettingsInput {
    #[validate(required, max_length(80))]
    site_name: String,
    #[validate(max_length(160))]
    tagline: Option<String>,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    contact_email: Option<String>,
    #[validate(max_length(500))]
    footer_text: Option<String>,
    /// A font alias from `vite.config.ts`, or `system`; left out, the current choice stays.
    #[validate(max_length(64))]
    body_font: Option<String>,
    #[validate(max_length(64))]
    heading_font: Option<String>,
    /// Left out, the current choice stays.
    analytics: Option<bool>,
    /// Left out, the current choice stays.
    block_publishing_with_errors: Option<bool>,
}

pub async fn edit(user: Authenticated<User>) -> laravel::Result<Page> {
    laravel::abort_unless(user.can_do(Permission::SettingsManage).await?, 403)?;

    let settings = settings::current().await?;
    // Not `modules`: that's the shared prop module pages and the sidebar read.
    let module_settings: Vec<_> = crate::modules::all_with_settings()
        .into_iter()
        .map(|module| json!({ "name": module.name(), "title": crate::modules::title(module.name()) }))
        .collect();

    Ok(inertia::render(
        "admin/Settings",
        props! {
            "settings" => settings.as_ref(),
            "fonts" => fonts::available(),
            "moduleSettings" => module_settings,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<SettingsInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.can_do(Permission::SettingsManage).await?, 403)?;

    let current = settings::current().await?;
    let body_font = input.body_font.unwrap_or_else(|| current.body_font.clone());
    let heading_font = input.heading_font.unwrap_or_else(|| current.heading_font.clone());

    // Only a changed choice is checked, so a font later removed from vite.config.ts (or not built
    // yet) doesn't block saving the other settings.
    if body_font != current.body_font && !fonts::is_choice(&body_font) {
        invalid!(body_font => "Choose one of the fonts on the list.");
    }
    if heading_font != current.heading_font && !fonts::is_choice(&heading_font) {
        invalid!(heading_font => "Choose one of the fonts on the list.");
    }

    settings::save(&SiteSettings {
        site_name: input.site_name,
        tagline: input.tagline.unwrap_or_default(),
        contact_email: input.contact_email.unwrap_or_default(),
        footer_text: input.footer_text.unwrap_or_default(),
        body_font,
        heading_font,
        analytics: input.analytics.unwrap_or(current.analytics),
        block_publishing_with_errors: input
            .block_publishing_with_errors
            .unwrap_or(current.block_publishing_with_errors),
    })
    .await?;

    Entry::new("settings.updated", "Updated the site settings")
        .by(user.id)
        .record()
        .await;

    inertia::flash("toast", "Settings saved.")?;

    Ok(Redirect::back())
}
