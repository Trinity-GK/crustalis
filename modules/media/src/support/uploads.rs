//! Adding a file to the library, for Admin → Media and the API alike. Documents are recognised by
//! their content, not their name; images are decoded and saved again, which drops their metadata
//! (GPS position included). Every upload is in the audit log.

use laravel::model::{create, update};
use laravel::storage;
use laravel::validation::invalid;

use cms_kernel::config::cms::Cms;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

use crate::models::{Media, MediaFolder};
use crate::support::{documents, images};

/// The largest file the library takes; its upload forms check it.
pub const MAX_UPLOAD_MEGABYTES: u64 = 10;

/// Adds `bytes`, named `original_name` on the uploader's device, to this site's library as `user`,
/// in `folder_id` when that folder exists. A file the library can't take is refused as invalid
/// input on `file`.
pub async fn upload(
    user: &User,
    original_name: &str,
    bytes: Vec<u8>,
    alt: Option<String>,
    folder_id: Option<u64>,
) -> laravel::Result<Media> {
    laravel::abort_unless(user.can_do(crate::MANAGE).await?, 403)?;

    let original_name: String = original_name.chars().take(255).collect();
    let folder_id = folder(folder_id).await?;

    let media = match documents::is_document_name(&original_name) {
        true => store_document(user, &original_name, bytes, alt, folder_id).await?,
        false => {
            let processed = match images::process(bytes).await {
                Ok(processed) => processed,
                Err(error) => invalid!(file => error.to_string()),
            };
            let mut media = images::store(processed, &original_name, alt, Some(user.id)).await?;
            if folder_id.is_some() {
                update!(media { folder_id: folder_id }).await?;
            }
            media
        }
    };

    Entry::new("media.uploaded", format!("Uploaded {original_name}"))
        .by(user.id)
        .on("media", media.id)
        .record()
        .await;

    Ok(media)
}

/// A folder of this site's library to upload into, if it exists.
async fn folder(id: Option<u64>) -> laravel::Result<Option<u64>> {
    match id {
        Some(id) => Ok(MediaFolder::in_library().find(id).await?.map(|folder| folder.id)),
        None => Ok(None),
    }
}

async fn store_document(
    user: &User,
    original_name: &str,
    bytes: Vec<u8>,
    alt: Option<String>,
    folder_id: Option<u64>,
) -> laravel::Result<Media> {
    let document = match documents::identify(original_name, &bytes) {
        Ok(document) => document,
        Err(error) => invalid!(file => error.to_string()),
    };

    let disk_name = laravel::config().section::<Cms>().media_disk.clone();
    let directory = laravel::str::Ulid::new().to_string().to_lowercase();
    let path = Media::document_path(&directory, original_name, document.extension);

    storage::disk(&disk_name)?.put(&path, bytes.as_slice()).await?;

    create!(Media {
        uploaded_by: user.id,
        disk: &disk_name,
        directory: &directory,
        original_name,
        mime: document.mime,
        size: i64::try_from(bytes.len()).unwrap_or(i64::MAX),
        width: 0,
        height: 0,
        alt,
        folder_id,
    })
    .await
}
