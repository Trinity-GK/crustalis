use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde::Serialize;

use crate::config::cms::Cms;
use crate::models::{ImageSources, Media, MediaUrls, Permission, User};
use crate::support::audit::Entry;
use crate::support::image_sizes::PrepareImageSizes;
use crate::support::{documents, images};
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
}

#[laravel::input]
#[validate(authenticated)]
pub struct EditMedia {
    #[validate(max_length(255))]
    alt: Option<String>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct MediaItem {
    #[serde(flatten)]
    media: Media,
    urls: MediaUrls,
    sources: Option<ImageSources>,
}

impl From<Media> for MediaItem {
    fn from(media: Media) -> Self {
        Self {
            urls: media.urls(),
            sources: media.preset_sources("thumbnail"),
            media,
        }
    }
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    authorize(&user).await?;

    let media = Media::query()
        .order_by(Media::id.desc())
        .paginate(48)
        .await?
        .map(MediaItem::from);

    Ok(inertia::render(
        "admin/media/Index",
        props! { media, "maxMegabytes" => MAX_UPLOAD_MEGABYTES },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(input): Valid<Upload>) -> laravel::Result<Redirect> {
    authorize(&user).await?;

    let original_name: String = input.file.client_name().chars().take(255).collect();
    let bytes = input.file.bytes().await?.to_vec();

    if documents::is_document_name(&original_name) {
        return store_document(&user, original_name, bytes, input.alt.clone()).await;
    }

    let processed = match images::process(bytes).await {
        Ok(processed) => processed,
        Err(error) => invalid!(file => error.to_string()),
    };

    let directory = laravel::str::Ulid::new().to_string().to_lowercase();
    let disk_name = laravel::config().section::<Cms>().media_disk.clone();
    let disk = storage::disk(&disk_name)?;

    for (variant, data) in [
        ("original", &processed.original),
        ("large", &processed.large),
        ("thumb", &processed.thumb),
    ] {
        disk.put(
            &format!("media/{directory}/{variant}.{}", processed.extension),
            data.as_slice(),
        )
        .await?;
    }

    let media = create!(Media {
        uploaded_by: user.id,
        disk: &disk_name,
        directory: &directory,
        original_name: &original_name,
        mime: processed.mime,
        size: i64::try_from(processed.original.len()).unwrap_or(i64::MAX),
        width: i32::try_from(processed.width).unwrap_or(i32::MAX),
        height: i32::try_from(processed.height).unwrap_or(i32::MAX),
        alt: input.alt.clone(),
        placeholder: Some(processed.placeholder.clone()),
    })
    .await?;

    Entry::new("media.uploaded", format!("Uploaded {original_name}"))
        .by(user.id)
        .on("media", media.id)
        .record()
        .await;

    // Make the copies for phones, tablets and screens now, so the first visitors don't wait.
    PrepareImageSizes { media }.dispatch().await?;

    inertia::flash("toast", "Image uploaded.")?;

    Ok(Redirect::back())
}

async fn store_document(
    user: &User,
    original_name: String,
    bytes: Vec<u8>,
    alt: Option<String>,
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
    })
    .await?;

    Entry::new("media.uploaded", format!("Uploaded {original_name}"))
        .by(user.id)
        .on("media", media.id)
        .record()
        .await;

    inertia::flash("toast", "File uploaded.")?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut media: Media,
    Valid(input): Valid<EditMedia>,
) -> laravel::Result<Redirect> {
    authorize(&user).await?;

    update!(media { alt: input.alt.clone() }).await?;

    inertia::flash("toast", "Alt text saved.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, media: Media) -> laravel::Result<Redirect> {
    authorize(&user).await?;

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
    laravel::abort_unless(user.can_do(Permission::MediaManage).await?, 403)
}
