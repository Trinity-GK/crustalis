//! Restoring an old version, or the module's own markup, saves a copy of it as the newest, so
//! history is never rewritten.

use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::templates::Version;
use cms_kernel::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct RestoreInput {
    /// The version to go back to; none for the module's own.
    version: Option<u64>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(key): Params<String>,
    Valid(input): Valid<RestoreInput>,
) -> laravel::Result<Redirect> {
    let starter = super::starter(&key)?;
    let template = super::saved(starter).await?;
    let (source, note) = match input.version {
        Some(id) => {
            let old = Version::find(id)
                .await?
                .filter(|version| version.template_id == template.id)
                .ok_or_else(|| laravel::abort(404))?;
            let note = format!("Restored from {}", old.created_at.strftime("%Y-%m-%d %H:%M"));
            (old.source, note)
        }
        None => (starter.source.to_owned(), "The module’s own".to_owned()),
    };
    create!(Version {
        template_id: template.id,
        source: source.as_str(),
        note: note.as_str(),
        created_by: Some(user.id),
    })
    .await?;
    super::record(
        &user,
        "pdf.template_restored",
        format!("Restored an earlier version of the PDF template “{}”", starter.name),
        &template,
    )
    .await;
    inertia::flash("toast", "Version restored.")?;

    Ok(Redirect::to(format!("/admin/pdf/templates/{}/edit", starter.key)))
}
