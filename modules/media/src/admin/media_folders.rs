//! Folders in the media library. Names are unique among a folder's siblings (ignoring case), a
//! folder can't move into itself or anything inside it, and only an empty folder is deleted,
//! unless its contents are moved up to its parent first.

use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Media, MediaFolder};
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

#[laravel::input]
#[validate(authenticated)]
pub struct FolderInput {
    #[validate(required, max_length(100))]
    name: String,
    parent_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteFolder {
    /// Move what's inside up to the parent instead of refusing.
    #[serde(default)]
    move_contents: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<FolderInput>,
) -> laravel::Result<Redirect> {
    authorize(&user).await?;

    let folders = MediaFolder::tree().await?;
    let name = checked(&input, &folders, None)?;

    let folder = create!(MediaFolder {
        parent_id: input.parent_id,
        name: &name,
    })
    .await?;

    Entry::new("media_folder.created", format!("Created the media folder {name}"))
        .by(user.id)
        .on("media_folder", folder.id)
        .record()
        .await;

    inertia::flash("toast", "Folder created.")?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut folder: MediaFolder,
    Valid(input): Valid<FolderInput>,
) -> laravel::Result<Redirect> {
    authorize(&user).await?;
    // Another site's folder gives 404 before anything in it moves.
    cms_kernel::support::sites::ensure_library_writable(folder.site_id)?;

    let folders = MediaFolder::tree().await?;
    let name = checked(&input, &folders, Some(folder.id))?;
    let (old_name, old_parent) = (folder.name.clone(), folder.parent_id);

    update!(folder {
        name: &name,
        parent_id: input.parent_id,
    })
    .await?;

    let description = match (old_name == name, old_parent == input.parent_id) {
        (false, _) => format!("Renamed the media folder {old_name} to {name}"),
        (true, false) => format!("Moved the media folder {name}"),
        (true, true) => format!("Saved the media folder {name}"),
    };
    Entry::new("media_folder.updated", description)
        .by(user.id)
        .on("media_folder", folder.id)
        .record()
        .await;

    inertia::flash("toast", "Folder saved.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    folder: MediaFolder,
    Valid(input): Valid<DeleteFolder>,
) -> laravel::Result<Redirect> {
    authorize(&user).await?;
    // Another site's folder gives 404 before anything in it moves.
    cms_kernel::support::sites::ensure_library_writable(folder.site_id)?;

    let folders = MediaFolder::tree().await?;
    let children: Vec<&MediaFolder> = folders.iter().filter(|f| f.parent_id == Some(folder.id)).collect();
    let files = Media::query().filter(Media::folder_id.eq(folder.id)).count().await?;

    if (!children.is_empty() || files > 0) && !input.move_contents {
        invalid!(move_contents => "This folder isn't empty. Move what's inside to the parent folder, or empty it first.");
    }

    // Moving up can meet a sibling of the same name: the moved folder gets a number after its name.
    for child in children {
        let mut name = child.name.clone();
        let mut number = 2;
        while MediaFolder::name_taken(&folders, folder.parent_id, &name, Some(child.id)) {
            name = format!("{} ({number})", child.name);
            number += 1;
        }
        let mut child = child.clone();
        update!(child {
            parent_id: folder.parent_id,
            name: &name,
        })
        .await?;
    }

    Media::query()
        .filter(Media::folder_id.eq(folder.id))
        .update()
        .folder_id(folder.parent_id)
        .await?;

    let (id, name) = (folder.id, folder.name.clone());
    folder.delete().await?;

    Entry::new("media_folder.deleted", format!("Deleted the media folder {name}"))
        .by(user.id)
        .on("media_folder", id)
        .record()
        .await;

    inertia::flash("toast", "Folder deleted.")?;

    Ok(Redirect::back())
}

/// The trimmed name, once it's free in the parent and the parent is a valid place for the folder.
fn checked(input: &FolderInput, folders: &[MediaFolder], folder: Option<u64>) -> laravel::Result<String> {
    let name = input.name.trim().to_owned();
    if name.is_empty() || name.contains('/') {
        invalid!(name => "Give the folder a name without slashes.");
    }

    if let Some(parent) = input.parent_id {
        if !folders.iter().any(|f| f.id == parent) {
            invalid!(parent_id => "That folder no longer exists.");
        }
        if let Some(folder) = folder
            && MediaFolder::with_descendants(folder, folders).contains(&parent)
        {
            invalid!(parent_id => "A folder can't move into itself or a folder inside it.");
        }
    }

    if MediaFolder::name_taken(folders, input.parent_id, &name, folder) {
        invalid!(name => "There's already a folder with that name here.");
    }

    Ok(name)
}

async fn authorize(user: &User) -> laravel::Result<()> {
    laravel::abort_unless(user.can_do(crate::MANAGE).await?, 403)
}
