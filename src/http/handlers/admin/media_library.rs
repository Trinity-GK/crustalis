//! Images to choose from while writing a page (the editor's image picker), as JSON. Anyone who can
//! write pages may browse them; uploading and deleting stay with `media.manage`.

use laravel::prelude::*;

use crate::http::handlers::admin::markdown_previews::may_write_pages;
use crate::http::handlers::admin::media::MediaItem;
use crate::http::handlers::admin::pages::escape_like;
use crate::models::{Media, User};

#[laravel::query]
pub struct LibraryFilters {
    #[default]
    search: String,
}

const LIMIT: u64 = 60;

pub async fn index(
    user: Authenticated<User>,
    Query(filters): Query<LibraryFilters>,
) -> laravel::Result<Json<Vec<MediaItem>>> {
    laravel::abort_unless(may_write_pages(&user).await?, 403)?;

    let mut query = Media::query();

    let search = filters.search.trim();
    if !search.is_empty() {
        let pattern = format!("%{}%", escape_like(search));
        query = query.filter(Media::original_name.like(pattern.clone()) | Media::alt.like(pattern));
    }

    let items = query
        .order_by(Media::id.desc())
        .limit(LIMIT)
        .get()
        .await?
        .into_iter()
        .map(MediaItem::from)
        .collect();

    Ok(Json(items))
}
