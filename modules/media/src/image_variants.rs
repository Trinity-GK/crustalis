//! `/img/{media}/w{width}[-{framing}].{avif|webp|jpg|png|gif}`: a media-library image at one of the fixed widths in
//! `images::WIDTHS`, as AVIF or WebP (whichever `IMAGE_FORMATS` offers) or in its own format, like @nuxt/image's local provider. Made on the
//! first request from the stored upload, kept next to it on the media disk, and served with a
//! year-long immutable cache header. Only listed widths and those formats are accepted, so a
//! visitor can't make the server encode endless sizes; that's why the URLs needn't be signed. An image
//! with a crop or focal point carries `Media::framing_key` in its names, and only the current key is
//! accepted, so a changed crop makes new copies instead of serving the old ones.

use laravel::prelude::*;

use crate::models::Media;
use crate::support::image_sizes;
use crate::support::images::{VariantFormat, WIDTHS};

pub async fn show(media: Media, Params((_, variant)): Params<(u64, String)>) -> laravel::Result<Response> {
    let Some((width, format)) = parse(&variant, &media) else {
        laravel::abort!(404);
    };

    let bytes = image_sizes::ensure(&media, width, format).await?;

    let mime = match format {
        VariantFormat::Avif => "image/avif",
        VariantFormat::Webp => "image/webp",
        VariantFormat::Original => media.mime.as_str(),
    };

    Ok(bytes
        .into_response()
        .with_header("content-type", mime)
        .with_header("cache-control", "public, max-age=31536000, immutable")
        .with_header("x-content-type-options", "nosniff"))
}

/// `w640.avif` → (640, Avif), for listed widths, the image's current framing key and its
/// own extension or one of the formats `IMAGE_FORMATS` offers.
fn parse(variant: &str, media: &Media) -> Option<(u32, VariantFormat)> {
    if !media.is_image() {
        return None;
    }

    let (name, extension) = variant.strip_prefix('w')?.split_once('.')?;
    let (width, key) = match name.split_once('-') {
        Some((width, key)) => (width, Some(key)),
        None => (name, None),
    };
    if key.map(str::to_owned) != media.framing_key() {
        return None;
    }
    let width: u32 = width.parse().ok()?;
    if !WIDTHS.contains(&width) {
        return None;
    }

    match extension {
        "avif" if media.offers(VariantFormat::Avif) => Some((width, VariantFormat::Avif)),
        "webp" if media.offers(VariantFormat::Webp) => Some((width, VariantFormat::Webp)),
        own if own == media.extension() => Some((width, VariantFormat::Original)),
        _ => None,
    }
}
