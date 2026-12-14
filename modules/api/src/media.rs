//! `POST /api/v1/media`: adds a file to the media library through the code Admin → Media uses, so
//! documents are recognised by their content, images lose their metadata (GPS included), and the
//! upload is in the audit log.

use laravel::http::UploadedFile;
use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::models::User;
use cms_kernel::support::fingerprint;
use cms_module_media::models::Media;
use cms_module_media::support::uploads::{self, MAX_UPLOAD_MEGABYTES};

use crate::guard::require_scope;
use crate::idempotency::{self, Answer};

/// The largest request body an upload may send: the file and the form around it.
pub const MAX_BODY_BYTES: usize = (MAX_UPLOAD_MEGABYTES as usize + 1) * 1024 * 1024;

#[laravel::input]
#[validate(authenticated)]
pub struct NewFile {
    #[validate(required, max_kilobytes(10240))]
    file: UploadedFile,
    #[validate(max_length(255))]
    alt: Option<String>,
    /// A folder of the library; the file goes to the top when it doesn't exist.
    folder_id: Option<u64>,
}

/// Uploads `file` (a multipart form, with optional `alt` and `folder_id`). Answers `201` with the
/// file and its addresses. An `Idempotency-Key` makes retries safe.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_scope(&user, "media:write").await?;
    let input: NewFile = request.validate().await?;
    let name = input.file.client_name().to_owned();
    let bytes = input.file.bytes().await?.to_vec();
    // What makes a retry the same request: the file's content, not its bytes in full.
    let sent = json!({
        "file": fingerprint::sha256(&bytes),
        "name": name,
        "alt": input.alt,
        "folder_id": input.folder_id,
    });

    idempotency::once(&request, &sent, || async move {
        let media = uploads::upload(&user, &name, bytes, input.alt, input.folder_id).await?;
        Ok(Answer::new(201, described(&media)))
    })
    .await
}

/// A file as the API describes it.
pub fn described(media: &Media) -> Value {
    let urls = media.urls();
    json!({
        "id": media.id,
        "original_name": media.original_name,
        "mime": media.mime,
        "size": media.size,
        "width": media.width,
        "height": media.height,
        "alt": media.alt,
        "folder_id": media.folder_id,
        "urls": { "original": urls.original, "large": urls.large, "thumb": urls.thumb },
        "created_at": media.created_at,
    })
}
