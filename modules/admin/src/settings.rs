use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use serde_json::json;

use cms_kernel::http::precognition::Form;
use cms_kernel::models::{Permission, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::settings::{self, SiteSettings};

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
    /// Left out, the current choice stays.
    block_publishing_with_errors: Option<bool>,
}

pub async fn edit(user: Authenticated<User>) -> laravel::Result<Page> {
    laravel::abort_unless(user.can_do(Permission::SettingsManage).await?, 403)?;

    let settings = settings::current().await?;
    // Not `modules`: that's the shared prop module pages and the sidebar read.
    let module_settings: Vec<_> = cms_kernel::modules::all_with_settings()
        .into_iter()
        .map(|module| json!({ "name": module.name(), "title": cms_kernel::modules::title(module.name()) }))
        .collect();

    Ok(inertia::render(
        "admin/Settings",
        props! {
            "settings" => settings.as_ref(),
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

    settings::save(&SiteSettings {
        site_name: input.site_name,
        tagline: input.tagline.unwrap_or_default(),
        contact_email: input.contact_email.unwrap_or_default(),
        footer_text: input.footer_text.unwrap_or_default(),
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
