//! The resized copies `/img` serves (see `handlers::image_variants`). Each is made on the first
//! request for it and kept; the Media page's "Prepare sizes" queues `PrepareImageSizes` to make them
//! all at once for a site that wants none of its visitors to wait. Uploads don't: that encoded every
//! width in every format straight away, most of them never asked for.

use laravel::queue::{Queueable, job};
use laravel::storage;

use crate::models::Media;
use crate::support::image_providers::{ImageConfig, Provider};
use crate::support::images::{self, LARGE, VariantFormat, WIDTHS};

/// A copy's file name in the media's directory: `w640.avif`, or `w640-{framing key}.jpg`.
pub fn name(media: &Media, width: u32, format: VariantFormat) -> String {
    let key = media.framing_key().map(|key| format!("-{key}")).unwrap_or_default();
    let extension = match format {
        VariantFormat::Avif => "avif",
        // WebP copies were lossless before 1.1 and several times larger; a new name has them made
        // again rather than served from the disk.
        VariantFormat::Webp => "lossy.webp",
        VariantFormat::Original => media.extension(),
    };

    format!("w{width}{key}.{extension}")
}

/// Every copy a `srcset` can ask for: the listed widths below the image's own, plus the first one
/// that covers it, in its own format and (except GIFs) in each format `IMAGE_FORMATS` offers.
pub fn wanted(media: &Media) -> Vec<(u32, VariantFormat)> {
    if !media.is_image() {
        return Vec::new();
    }

    let own = media.shown_size().0;
    let covering = WIDTHS
        .iter()
        .position(|&width| width >= own)
        .unwrap_or(WIDTHS.len() - 1);
    let formats: Vec<VariantFormat> = std::iter::once(VariantFormat::Original)
        .chain(media.formats())
        .collect();

    WIDTHS[..=covering]
        .iter()
        .flat_map(|&width| formats.iter().map(move |&format| (width, format)))
        .collect()
}

/// The copy's bytes, encoded and stored first if it doesn't exist yet.
pub async fn ensure(media: &Media, width: u32, format: VariantFormat) -> laravel::Result<Vec<u8>> {
    let disk = storage::disk(&media.disk)?;
    let path = format!("media/{}/{}", media.directory, name(media, width, format));

    if disk.exists(&path).await? {
        return Ok(disk.get_with_limit(&path, 32 * 1024 * 1024).await?.to_vec());
    }

    // The 1,600 px copy is plenty for the smaller widths and far quicker to decode.
    let source = match width <= LARGE {
        true => media.path("large"),
        false => media.path("original"),
    };
    let original = disk.get_with_limit(&source, 64 * 1024 * 1024).await?;
    let bytes = images::variant(original.to_vec(), width, format, media.crop()).await?;
    disk.put(&path, bytes.as_slice()).await?;

    Ok(bytes)
}

/// Makes every missing copy of an image. Only the built-in provider serves stored copies; imgproxy
/// and Cloudflare resize on their own.
#[derive(Queueable)]
pub struct PrepareImageSizes {
    pub media: Media,
}

#[job(tries = 2, timeout = 10.minutes())]
impl PrepareImageSizes {
    async fn handle(self) -> laravel::Result<()> {
        let provider = laravel::config().section::<ImageConfig>().resolve();
        if !matches!(provider.unwrap_or(Provider::Local), Provider::Local) {
            return Ok(());
        }

        for (width, format) in wanted(&self.media) {
            ensure(&self.media, width, format).await?;
        }

        Ok(())
    }
}
