use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::precognition::Form;
use crate::models::{Permission, User};
use crate::support::audit::Entry;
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
}

pub async fn edit(user: Authenticated<User>) -> laravel::Result<Page> {
    laravel::abort_unless(user.can_do(Permission::SettingsManage).await?, 403)?;

    let settings = settings::current().await?;

    Ok(inertia::render(
        "admin/Settings",
        props! { "settings" => settings.as_ref() },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<SettingsInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.can_do(Permission::SettingsManage).await?, 403)?;

    settings::save(&SiteSettings {
        site_name: input.site_name,
        tagline: input.tagline.unwrap_or_default(),
        contact_email: input.contact_email.unwrap_or_default(),
        footer_text: input.footer_text.unwrap_or_default(),
    })
    .await?;

    Entry::new("settings.updated", "Updated the site settings")
        .by(user.id)
        .record()
        .await;

    inertia::flash("toast", "Settings saved.")?;

    Ok(Redirect::back())
}
