//! Search, filters and sort for the media library and the media picker. With no search or filter
//! a folder lists only what's filed directly in it (no folder: the top level); with one, it looks
//! through the folder and everything inside it (no folder: the whole library).

use laravel::db::{self, Builder};
use laravel::prelude::*;

use crate::http::handlers::admin::pages::escape_like;
use crate::models::{Media, MediaFolder};
use crate::support::media_usage;

const SMALL_BYTES: i64 = 500 * 1024;
const LARGE_BYTES: i64 = 5 * 1024 * 1024;

#[laravel::query]
pub struct MediaFilters {
    pub folder: Option<u64>,
    #[default]
    pub search: String,
    /// `image` or `document`.
    pub kind: Option<String>,
    /// `landscape`, `portrait` or `square`.
    pub orientation: Option<String>,
    /// `small` (under 500 KB), `medium` or `large` (over 5 MB).
    pub size: Option<String>,
    /// Uploaded in the last `day`, `week`, `month` or `year`.
    pub date: Option<String>,
    #[default]
    pub unused: bool,
    /// Images without alt text, which screen readers can't describe.
    #[default]
    pub no_alt: bool,
    /// `newest` (the default), `oldest`, `name`, `largest` or `smallest`.
    pub sort: Option<String>,
}

impl MediaFilters {
    pub fn is_filtering(&self) -> bool {
        !self.search.trim().is_empty()
            || self.kind.is_some()
            || self.orientation.is_some()
            || self.size.is_some()
            || self.date.is_some()
            || self.unused
            || self.no_alt
    }

    pub async fn query(&self, folders: &[MediaFolder]) -> laravel::Result<Builder<Media>> {
        let mut query = Media::in_library();

        query = match (self.folder, self.is_filtering()) {
            (Some(folder), true) => {
                query.filter(Media::folder_id.is_in(MediaFolder::with_descendants(folder, folders)))
            }
            (Some(folder), false) => query.filter(Media::folder_id.eq(folder)),
            (None, true) => query,
            (None, false) => query.filter(Media::folder_id.is_null()),
        };

        let search = self.search.trim();
        if !search.is_empty() {
            let pattern = format!("%{}%", escape_like(search));
            query = query.filter(
                Media::original_name.like(pattern.clone())
                    | Media::alt.like(pattern.clone())
                    | Media::caption.like(pattern),
            );
        }

        query = match self.kind.as_deref() {
            Some("image") => query.filter(Media::mime.like("image/%")),
            Some("document") => query.filter(!Media::mime.like("image/%")),
            _ => query,
        };

        query = match self.orientation.as_deref() {
            Some("landscape") => query.filter(Media::mime.like("image/%") & db::raw!("width > height")),
            Some("portrait") => query.filter(Media::mime.like("image/%") & db::raw!("width < height")),
            Some("square") => query.filter(Media::mime.like("image/%") & db::raw!("width = height")),
            _ => query,
        };

        query = match self.size.as_deref() {
            Some("small") => query.filter(Media::size.lt(SMALL_BYTES)),
            Some("medium") => query.filter(Media::size.ge(SMALL_BYTES) & Media::size.le(LARGE_BYTES)),
            Some("large") => query.filter(Media::size.gt(LARGE_BYTES)),
            _ => query,
        };

        let since = match self.date.as_deref() {
            Some("day") => Some(1),
            Some("week") => Some(7),
            Some("month") => Some(30),
            Some("year") => Some(365),
            _ => None,
        };
        if let Some(days) = since {
            query = query.filter(Media::created_at.ge(laravel::now().minus(days.days()).timestamp()));
        }

        if self.no_alt {
            query = query.filter(Media::mime.like("image/%") & (Media::alt.is_null() | Media::alt.eq("")));
        }

        if self.unused {
            let used: Vec<u64> = media_usage::all().await?.into_keys().collect();
            if !used.is_empty() {
                query = query.filter(!Media::id.is_in(used));
            }
        }

        Ok(match self.sort.as_deref() {
            Some("oldest") => query.order_by(Media::id.asc()),
            Some("name") => query.order_by(Media::original_name.asc()),
            Some("largest") => query.order_by(Media::size.desc()),
            Some("smallest") => query.order_by(Media::size.asc()),
            _ => query.order_by(Media::id.desc()),
        })
    }
}
