use laravel::model::model;
use laravel::time::Timestamp;
use serde::Serialize;
use ts_rs::TS;

use crate::config::cms::Cms;

/// An uploaded image. Files live on the public disk under `media/{directory}/` as `original.{ext}`
/// plus resized `thumb.{ext}` and `large.{ext}` copies, all re-encoded so no upload metadata survives.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct Media {
    pub id: u64,
    pub uploaded_by: Option<u64>,
    pub disk: String,
    pub directory: String,
    pub original_name: String,
    pub mime: String,
    pub size: i64,
    pub width: i32,
    pub height: i32,
    pub alt: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct MediaUrls {
    pub original: String,
    pub large: String,
    pub thumb: String,
}

impl Media {
    pub fn extension(&self) -> &'static str {
        match self.mime.as_str() {
            "image/png" => "png",
            "image/gif" => "gif",
            "image/webp" => "webp",
            _ => "jpg",
        }
    }

    pub fn path(&self, variant: &str) -> String {
        format!("media/{}/{variant}.{}", self.directory, self.extension())
    }

    /// Public URLs: relative (`/storage/…`) on the local public disk, so they work on both services
    /// and in Markdown; under `MEDIA_URL` (a bucket or CDN) on an object store.
    pub fn urls(&self) -> MediaUrls {
        let base = laravel::config().section::<Cms>().media_base(&self.disk);
        let url = |variant: &str| format!("{base}/{}", self.path(variant));

        MediaUrls {
            original: url("original"),
            large: url("large"),
            thumb: url("thumb"),
        }
    }
}
