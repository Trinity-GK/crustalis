use laravel::model::model;
use laravel::time::Timestamp;
use serde::Serialize;
use ts_rs::TS;

use crate::config::cms::Cms;
use crate::support::documents;
use crate::support::images::WIDTHS;

/// An uploaded image or document. Files live on the media disk under `media/{directory}/`. Images
/// are stored as `original.{ext}` plus resized `thumb.{ext}` and `large.{ext}` copies, all
/// re-encoded so no upload metadata survives. Documents (PDFs and the like, see `documents`) are
/// stored once, as they were uploaded, under a URL-safe version of their name.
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
    pub fn is_image(&self) -> bool {
        self.mime.starts_with("image/")
    }

    pub fn extension(&self) -> &'static str {
        match self.mime.as_str() {
            "image/png" => "png",
            "image/gif" => "gif",
            "image/webp" => "webp",
            "image/jpeg" => "jpg",
            other => documents::extension_for(other).unwrap_or("bin"),
        }
    }

    /// Where a variant is stored. Documents have one file, whatever the variant.
    pub fn path(&self, variant: &str) -> String {
        match self.is_image() {
            true => format!("media/{}/{variant}.{}", self.directory, self.extension()),
            false => Self::document_path(&self.directory, &self.original_name, self.extension()),
        }
    }

    pub fn document_path(directory: &str, original_name: &str, extension: &str) -> String {
        format!("media/{directory}/{}.{extension}", documents::file_stem(original_name))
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

    /// A `srcset` of `/img` variants up to `max` pixels wide, as `extension` (`avif` or the image's
    /// own). Widths at or beyond the image's own are one entry at its real width, never upscaled.
    pub fn srcset(&self, extension: &str, max: u32) -> String {
        let own = u32::try_from(self.width.max(1)).unwrap_or(1);
        let mut entries: Vec<String> = WIDTHS
            .iter()
            .filter(|&&width| width < own && width <= max)
            .map(|width| format!("/img/{}/w{width}.{extension} {width}w", self.id))
            .collect();

        if let Some(&covering) = WIDTHS.iter().find(|&&width| width >= own.min(max)) {
            let shown = own.min(covering);
            if own <= max || entries.is_empty() {
                entries.push(format!("/img/{}/w{covering}.{extension} {shown}w", self.id));
            }
        }

        entries.join(", ")
    }

    /// Whether `/img` offers an AVIF copy: GIFs keep only their own format.
    pub fn has_avif(&self) -> bool {
        self.is_image() && self.mime != "image/gif"
    }
}
