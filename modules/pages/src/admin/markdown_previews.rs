//! The page editor's live preview: Markdown rendered exactly as the public site renders it
//! (sanitized, with responsive images), returned as JSON.

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::support::markdown;
use cms_kernel::models::User;
use cms_module_media::support::responsive_images;

#[laravel::input]
#[validate(authenticated)]
pub struct PreviewInput {
    #[serde(default)]
    #[validate(max_length(100000))]
    body: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct MarkdownPreview {
    html: String,
}

pub async fn store(
    user: Authenticated<User>,
    Valid(input): Valid<PreviewInput>,
) -> laravel::Result<Json<MarkdownPreview>> {
    laravel::abort_unless(may_write_pages(&user).await?, 403)?;

    let html = responsive_images::enhance(&markdown::to_safe_html(&input.body)).await?;

    Ok(Json(MarkdownPreview { html }))
}

pub use crate::support::editing::may_write_pages;
