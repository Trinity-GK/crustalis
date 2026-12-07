//! The page editor's live preview: Markdown rendered exactly as the public site renders it
//! (sanitized, with responsive images), returned as JSON.

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::models::{Permission, User};
use crate::support::{markdown, responsive_images};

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

pub async fn may_write_pages(user: &User) -> laravel::Result<bool> {
    Ok(user.can_do(Permission::PagesEdit).await? || user.can_do(Permission::PagesCreate).await?)
}
