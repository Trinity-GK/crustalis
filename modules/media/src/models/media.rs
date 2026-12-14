use laravel::db::Builder;
use laravel::model::{Changes, Draft, Hooks, model};
use laravel::time::Timestamp;
use serde::Serialize;
use ts_rs::TS;

use crate::support::documents;
use crate::support::image_providers;
use crate::support::images::{Crop, VariantFormat, WIDTHS};
use cms_kernel::config::cms::Cms;
use cms_kernel::support::sites;

/// An uploaded image or document. Files live on the media disk under `media/{directory}/`. Images
/// are stored as `original.{ext}` plus resized `thumb.{ext}` and `large.{ext}` copies, all
/// re-encoded so no upload metadata survives. Documents (PDFs and the like, see `documents`) are
/// stored once, as they were uploaded, under a URL-safe version of their name.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct Media {
    pub id: u64,
    /// The site whose library it's in, or `None` when every site shares it.
    pub site_id: Option<u64>,
    pub uploaded_by: Option<u64>,
    pub disk: String,
    pub directory: String,
    pub original_name: String,
    pub mime: String,
    pub size: i64,
    pub width: i32,
    pub height: i32,
    pub alt: Option<String>,
    /// A line shown under the image; searched along with the name and alt text.
    pub caption: Option<String>,
    /// The library folder it's filed in; `None` is the top level.
    pub folder_id: Option<u64>,
    /// Where the eye should land, as percentages across and down; `None` is the centre. Used for
    /// CSS `object-position` and an image service's gravity.
    pub focal_x: Option<f64>,
    pub focal_y: Option<f64>,
    /// The part of the image to show, as percentages (see `images::Crop`); `None` is all of it.
    pub crop_x: Option<f64>,
    pub crop_y: Option<f64>,
    pub crop_width: Option<f64>,
    pub crop_height: Option<f64>,
    /// The aspect ratio the crop was drawn with, such as `16:9`, for the editor; `None` is free.
    pub crop_aspect: Option<String>,
    /// A tiny JPEG `data:` URI shown blurred until the image loads (see `images::placeholder`).
    #[serde(skip)]
    #[ts(skip)]
    pub placeholder: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// What an `<img>`/`<picture>` needs for a media-library image (see `Image.vue`): built on the
/// server because an image provider's URLs may be signed.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct ImageSources {
    pub src: String,
    pub srcset: String,
    pub avif: Option<String>,
    pub webp: Option<String>,
    /// A tiny blurred stand-in as a `data:` URI, if one was made.
    pub placeholder: Option<String>,
    pub width: i32,
    pub height: i32,
    /// The focal point as CSS `object-position`, such as `30% 70%`.
    pub position: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct MediaUrls {
    pub original: String,
    pub large: String,
    pub thumb: String,
}

impl Hooks for Media {
    async fn creating(media: &mut Draft<Self>) -> laravel::Result<()> {
        if media.get(Self::site_id).is_none_or(Option::is_none) && !sites::shares_media().await? {
            media.set(Self::site_id, Some(sites::current_id()));
        }
        Ok(())
    }

    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        sites::ensure_library_writable(self.site_id)
    }

    async fn deleting(&self) -> laravel::Result<()> {
        sites::ensure_library_writable(self.site_id)
    }
}

impl Media {
    /// The current site's library: its own files and the shared ones.
    pub fn in_library() -> Builder<Self> {
        Self::query().filter(Self::site_id.is_null() | Self::site_id.eq(sites::current_id()))
    }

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

    /// A `srcset` of resized copies (from the image provider) up to `max` pixels wide, as `format`.
    /// Widths at or beyond the image's own are one entry at its real width, never upscaled.
    pub fn srcset(&self, format: VariantFormat, max: u32) -> String {
        let own = self.shown_size().0;
        let mut entries: Vec<String> = WIDTHS
            .iter()
            .filter(|&&width| width < own && width <= max)
            .map(|&width| format!("{} {width}w", image_providers::url(self, width, format)))
            .collect();

        if let Some(&covering) = WIDTHS.iter().find(|&&width| width >= own.min(max)) {
            let shown = own.min(covering);
            if own <= max || entries.is_empty() {
                entries.push(format!("{} {shown}w", image_providers::url(self, covering, format)));
            }
        }

        entries.join(", ")
    }

    /// `sources` sized for a named preset (see `image_presets`), or `None` for documents and
    /// unknown names.
    pub fn preset_sources(&self, preset: &str) -> Option<ImageSources> {
        self.sources(crate::support::image_presets::get(preset)?.width)
    }

    /// `srcset`s up to `max` pixels wide for `Image.vue`, or `None` for documents.
    pub fn sources(&self, max: u32) -> Option<ImageSources> {
        if !self.is_image() {
            return None;
        }

        let srcset = self.srcset(VariantFormat::Original, max);
        let src = srcset.rsplit(", ").next()?.split(' ').next()?.to_owned();

        Some(ImageSources {
            src,
            avif: self
                .offers(VariantFormat::Avif)
                .then(|| self.srcset(VariantFormat::Avif, max)),
            webp: self
                .offers(VariantFormat::Webp)
                .then(|| self.srcset(VariantFormat::Webp, max)),
            placeholder: self.placeholder.clone(),
            srcset,
            width: i32::try_from(self.shown_size().0).unwrap_or(i32::MAX),
            height: i32::try_from(self.shown_size().1).unwrap_or(i32::MAX),
            position: self.object_position(),
        })
    }

    /// The saved crop, clamped again so a row edited by hand can't reach outside the image.
    pub fn crop(&self) -> Option<Crop> {
        match (self.crop_x, self.crop_y, self.crop_width, self.crop_height) {
            (Some(x), Some(y), Some(width), Some(height)) => {
                Crop::clamped(x, y, width, height).filter(|crop| !crop.is_whole())
            }
            _ => None,
        }
    }

    /// The focal point as fractions (0–1) across and down the image as shown, after the crop.
    pub fn focus(&self) -> (f64, f64) {
        let fraction = |value: Option<f64>| {
            value
                .filter(|value| value.is_finite())
                .unwrap_or(50.0)
                .clamp(0.0, 100.0)
        };
        let (x, y) = (fraction(self.focal_x), fraction(self.focal_y));

        match self.crop() {
            Some(crop) => (
                ((x - crop.x) / crop.width).clamp(0.0, 1.0),
                ((y - crop.y) / crop.height).clamp(0.0, 1.0),
            ),
            None => (x / 100.0, y / 100.0),
        }
    }

    pub fn object_position(&self) -> String {
        let (x, y) = self.focus();
        format!("{}% {}%", (x * 1000.0).round() / 10.0, (y * 1000.0).round() / 10.0)
    }

    /// The original's size after the crop.
    pub fn shown_size(&self) -> (u32, u32) {
        let width = u32::try_from(self.width.max(1)).unwrap_or(1);
        let height = u32::try_from(self.height.max(1)).unwrap_or(1);

        match self.crop() {
            Some(crop) => {
                let (_, _, width, height) = crop.pixels(width, height);
                (width, height)
            }
            None => (width, height),
        }
    }

    /// A short fingerprint of the focal point and crop, part of every resized copy's name and URL,
    /// so changing either makes new copies rather than serving cached ones. `None` when neither is
    /// set, which keeps the plain names (`w640.jpg`) of untouched images.
    pub fn framing_key(&self) -> Option<String> {
        use sha2::{Digest, Sha256};

        let crop = self.crop();
        if crop.is_none() && self.focal_x.is_none() && self.focal_y.is_none() {
            return None;
        }

        let (x, y) = self.focus();
        let crop = crop.map(|crop| format!("{:.2},{:.2},{:.2},{:.2}", crop.x, crop.y, crop.width, crop.height));
        let digest = Sha256::digest(format!("{x:.4},{y:.4}|{}", crop.unwrap_or_default()));

        Some(hex::encode(&digest[..4]))
    }

    /// The formats offered ahead of the image's own, AVIF first (`IMAGE_FORMATS`): GIFs keep only
    /// their own format.
    pub fn formats(&self) -> Vec<VariantFormat> {
        match self.is_image() && self.mime != "image/gif" {
            true => crate::support::image_providers::formats(),
            false => Vec::new(),
        }
    }

    pub fn offers(&self, format: VariantFormat) -> bool {
        self.formats().contains(&format)
    }
}
