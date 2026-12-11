//! Restoring an old version saves a copy of it as the newest, so history is never rewritten.

use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{Template, Version};
use cms_kernel::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct RestoreInput {
    #[validate(required)]
    version: u64,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    template: Template,
    Valid(input): Valid<RestoreInput>,
) -> laravel::Result<Redirect> {
    let old = Version::find(input.version)
        .await?
        .filter(|version| version.template_id == template.id)
        .ok_or_else(|| laravel::abort(404))?;
    let note = format!("Restored from {}", old.created_at.strftime("%Y-%m-%d %H:%M"));
    create!(Version {
        template_id: template.id,
        locale: old.locale.as_str(),
        subject: old.subject.as_str(),
        preheader: old.preheader.as_str(),
        mjml: old.mjml.as_str(),
        note: note.as_str(),
        created_by: Some(user.id),
    })
    .await?;
    super::record(
        &user,
        "email.template_restored",
        format!("Restored an older version of email template “{}”", template.name),
        &template,
    )
    .await;
    inertia::flash("toast", "Version restored.")?;

    Ok(Redirect::to(format!(
        "/admin/email/templates/{}/edit?locale={}",
        template.id, old.locale
    )))
}
