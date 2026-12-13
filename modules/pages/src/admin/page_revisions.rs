//! Restoring a page revision, of the original or of a translation (`editing::restore_revision`,
//! which the AI tools use too). The current version is snapshotted first, so a restore is undoable.

use laravel::inertia;
use laravel::prelude::*;

use crate::admin::pages;
use crate::models::{Page as CmsPage, PageRevision};
use crate::support::editing::{self, Saved};
use cms_kernel::models::User;

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut page: CmsPage,
    Params((_, revision_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    let Some(revision) = PageRevision::find(revision_id).await? else {
        laravel::abort!(404);
    };
    let toast = match editing::restore_revision(&user, &mut page, &revision).await? {
        Saved::Saved => "Earlier version restored.",
        Saved::Proposed => "Your changes were sent for approval.",
    };
    inertia::flash("toast", toast)?;

    Ok(pages::editor(&page))
}
