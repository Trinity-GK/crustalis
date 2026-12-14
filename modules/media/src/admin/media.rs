use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde::Serialize;

use cms_kernel::config::cms::Cms;
use std::collections::BTreeMap;

use crate::models::{ImageSources, Media, MediaFolder, MediaUrls};
use crate::support::media_search::MediaFilters;
use crate::support::media_usage::{self, Usage};
use crate::support::{documents, images};
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use ts_rs::TS;

/// Uploads stay under the framework's default 16 MB form limit, so no extra middleware is needed.
pub const MAX_UPLOAD_MEGABYTES: u64 = 10;

#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(required, max_kilobytes(10240))]
    file: UploadedFile,
    #[validate(max_length(255))]
    alt: Option<String>,
    folder_id: Option<u64>,
    /// One of several files uploaded together: the screen says how it went once, at the end.
    #[serde(default)]
    batch: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct EditMedia {
    #[validate(max_length(255))]
    alt: Option<String>,
    #[validate(max_length(1000))]
    caption: Option<String>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct MediaItem {
    #[serde(flatten)]
    media: Media,
    urls: MediaUrls,
    sources: Option<ImageSources>,
    /// Pages, entries and settings that show or link to it.
    usages: Vec<Usage>,
}

impl MediaItem {
    pub fn new(media: Media, usages: &BTreeMap<u64, Vec<Usage>>) -> Self {
        Self {
            urls: media.urls(),
            sources: media.preset_sources("thumbnail"),
            usages: usages.get(&media.id).cloned().unwrap_or_default(),
            media,
        }
    }
}

pub async fn index(user: Authenticated<User>, Query(filters): Query<MediaFilters>) -> laravel::Result<Page> {
    authorize(&user).await?;

    let folders = MediaFolder::tree().await?;
    let usages = media_usage::all().await?;
    let media = filters
        .query(&folders)
        .await?
        .paginate(48)
        .await?
        .map(|media| MediaItem::new(media, &usages));

    Ok(inertia::render(
        "admin/media/Index",
        props! { media, folders, "maxMegabytes" => MAX_UPLOAD_MEGABYTES },
    ))
}

/// A folder to upload into, if it exists.
async fn upload_folder(id: Option<u64>) -> laravel::Result<Option<u64>> {
    match id {
        Some(id) => Ok(MediaFolder::in_library().find(id).await?.map(|folder| folder.id)),
        None => Ok(None),
    }
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(input): Valid<Upload>) -> laravel::Result<Redirect> {
    authorize(&user).await?;

    let original_name: String = input.file.client_name().chars().take(255).collect();
    let bytes = input.file.bytes().await?.to_vec();
    let folder_id = upload_folder(input.folder_id).await?;

    if documents::is_document_name(&original_name) {
        let redirect = store_document(&user, original_name, bytes, input.alt.clone(), folder_id).await?;
        if !input.batch {
            inertia::flash("toast", "File uploaded.")?;
        }
        return Ok(redirect);
    }

    let processed = match images::process(bytes).await {
        Ok(processed) => processed,
        Err(error) => invalid!(file => error.to_string()),
    };

    let mut media = images::store(processed, &original_name, input.alt.clone(), Some(user.id)).await?;
    if folder_id.is_some() {
        update!(media { folder_id: folder_id }).await?;
    }

    Entry::new("media.uploaded", format!("Uploaded {original_name}"))
        .by(user.id)
        .on("media", media.id)
        .record()
        .await;

    if !input.batch {
        inertia::flash("toast", "Image uploaded.")?;
    }

    Ok(Redirect::back())
}

async fn store_document(
    user: &User,
    original_name: String,
    bytes: Vec<u8>,
    alt: Option<String>,
    folder_id: Option<u64>,
) -> laravel::Result<Redirect> {
    let document = match documents::identify(&original_name, &bytes) {
        Ok(document) => document,
        Err(error) => invalid!(file => error.to_string()),
    };

    let disk_name = laravel::config().section::<Cms>().media_disk.clone();
    let directory = laravel::str::Ulid::new().to_string().to_lowercase();
    let path = Media::document_path(&directory, &original_name, document.extension);

    storage::disk(&disk_name)?.put(&path, bytes.as_slice()).await?;

    let media = create!(Media {
        uploaded_by: user.id,
        disk: &disk_name,
        directory: &directory,
        original_name: &original_name,
        mime: document.mime,
        size: i64::try_from(bytes.len()).unwrap_or(i64::MAX),
        width: 0,
        height: 0,
        alt,
        folder_id,
    })
    .await?;

    Entry::new("media.uploaded", format!("Uploaded {original_name}"))
        .by(user.id)
        .on("media", media.id)
        .record()
        .await;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut media: Media,
    Valid(input): Valid<EditMedia>,
) -> laravel::Result<Redirect> {
    authorize(&user).await?;
    // Another site's file gives 404 before anything on disk changes.
    cms_kernel::support::sites::ensure_library_writable(media.site_id)?;

    update!(media {
        alt: input.alt.clone(),
        caption: input.caption.clone(),
    })
    .await?;

    inertia::flash("toast", "Saved.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, media: Media) -> laravel::Result<Redirect> {
    authorize(&user).await?;
    // Another site's file gives 404 before anything on disk changes.
    cms_kernel::support::sites::ensure_library_writable(media.site_id)?;

    storage::disk(&media.disk)?
        .delete_directory(&format!("media/{}", media.directory))
        .await?;

    let (id, name) = (media.id, media.original_name.clone());
    media.delete().await?;

    Entry::new("media.deleted", format!("Deleted {name}"))
        .by(user.id)
        .on("media", id)
        .record()
        .await;

    inertia::flash("toast", "File deleted.")?;

    Ok(Redirect::back())
}

async fn authorize(user: &User) -> laravel::Result<()> {
    laravel::abort_unless(user.can_do(crate::MANAGE).await?, 403)
}
