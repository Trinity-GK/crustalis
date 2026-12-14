use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use serde::Serialize;

use std::collections::BTreeMap;

use crate::models::{ImageSources, Media, MediaFolder, MediaUrls};
use crate::support::media_search::MediaFilters;
use crate::support::media_usage::{self, Usage};
use crate::support::uploads;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use ts_rs::TS;

/// Uploads stay under the framework's default 16 MB form limit, so no extra middleware is needed.
pub use crate::support::uploads::MAX_UPLOAD_MEGABYTES;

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

pub async fn store(Authenticated(user): Authenticated<User>, Valid(input): Valid<Upload>) -> laravel::Result<Redirect> {
    authorize(&user).await?;

    let bytes = input.file.bytes().await?.to_vec();
    let media = uploads::upload(
        &user,
        input.file.client_name(),
        bytes,
        input.alt.clone(),
        input.folder_id,
    )
    .await?;

    if !input.batch {
        let toast = match media.width == 0 {
            true => "File uploaded.",
            false => "Image uploaded.",
        };
        inertia::flash("toast", toast)?;
    }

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
