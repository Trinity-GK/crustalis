//! The media picker in forms (the editor's image picker, the share image), as JSON: the same
//! folders, search and filters as the Media page. Anyone who can write pages may browse; uploading,
//! moving and deleting stay with `media.manage`.

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_module_media::admin::media::MediaItem;
use cms_module_media::models::MediaFolder;
use cms_module_media::support::media_search::MediaFilters;
use cms_module_media::support::media_usage;

const LIMIT: u64 = 60;

#[derive(Serialize, TS)]
#[ts(export)]
pub struct MediaLibrary {
    folders: Vec<MediaFolder>,
    items: Vec<MediaItem>,
}

pub async fn index(
    user: Authenticated<User>,
    Query(filters): Query<MediaFilters>,
) -> laravel::Result<Json<MediaLibrary>> {
    laravel::abort_unless(may_write_pages(&user).await?, 403)?;

    let folders = MediaFolder::tree().await?;
    let usages = media_usage::all().await?;
    let items = filters
        .query(&folders)
        .await?
        .limit(LIMIT)
        .get()
        .await?
        .into_iter()
        .map(|media| MediaItem::new(media, &usages))
        .collect();

    Ok(Json(MediaLibrary { folders, items }))
}

/// The editor's media picker is for people who write content.
async fn may_write_pages(user: &User) -> laravel::Result<bool> {
    Ok(user.can_do(crate::permissions::PAGES_EDIT).await? || user.can_do(crate::permissions::PAGES_CREATE).await?)
}
