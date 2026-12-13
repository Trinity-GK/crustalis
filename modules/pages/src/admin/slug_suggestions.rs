//! The slug the editor suggests while a title is typed, as JSON. It comes from `support::slugs`,
//! so it follows the site's slug rules and matches what the AI assistant and imports make.

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::models::PagePolicy;
use crate::support::content_types::{self, PAGE};
use crate::support::slugs;
use cms_kernel::models::User;

#[laravel::query]
pub struct SlugRequest {
    #[default]
    #[validate(max_length(255))]
    title: String,
    /// The content type's key, for the fallback (`page-k3x9q2ab`); a page when empty or unknown.
    #[default]
    #[validate(max_length(100))]
    content_type: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct SlugSuggestion {
    pub slug: String,
    /// The title had nothing to make a slug from, so this is the fallback: the editor keeps a
    /// fallback it already suggested instead of changing it on every key.
    pub fallback: bool,
}

pub async fn index(
    user: Authenticated<User>,
    Query(request): Query<SlugRequest>,
) -> laravel::Result<Json<SlugSuggestion>> {
    user.authorize(PagePolicy::view_any, ()).await?;

    let kind = content_types::find(&request.content_type).unwrap_or(&PAGE);
    let (slug, fallback) = slugs::generate(&request.title, kind.key).await?;

    Ok(Json(SlugSuggestion { slug, fallback }))
}
