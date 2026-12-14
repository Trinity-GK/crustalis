//! Moving files between media-library folders, one or many at once.

use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Media, MediaFolder};
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

#[laravel::input]
#[validate(authenticated)]
pub struct Move {
    #[validate(bail, min_items(1), max_items(500), each(exists(Media::id)))]
    ids: Vec<u64>,
    /// `None` is the top level.
    folder_id: Option<u64>,
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(input): Valid<Move>) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.can_do(crate::MANAGE).await?, 403)?;

    let folder = match input.folder_id {
        Some(id) => match MediaFolder::in_library().find(id).await? {
            Some(folder) => Some(folder),
            None => invalid!(folder_id => "That folder no longer exists."),
        },
        None => None,
    };

    Media::in_library()
        .filter(Media::id.is_in(input.ids.clone()))
        .update()
        .folder_id(input.folder_id)
        .await?;

    let count = input.ids.len();
    let description = match folder {
        Some(folder) => format!("Moved {count} file(s) to {}", folder.name),
        None => format!("Moved {count} file(s) to the top level"),
    };
    let mut entry = Entry::new("media.moved", description).by(user.id);
    if let [id] = input.ids.as_slice() {
        entry = entry.on("media", *id);
    }
    entry.record().await;

    inertia::flash("toast", "Moved.")?;

    Ok(Redirect::back())
}
