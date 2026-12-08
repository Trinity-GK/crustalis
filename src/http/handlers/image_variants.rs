//! `/img/{media}/w{width}[-{framing}].{avif|jpg|png|gif}`: a media-library image at one of the fixed widths in
//! `images::WIDTHS`, as AVIF or in its own format, like @nuxt/image's local provider. Made on the
//! first request from the stored upload, kept next to it on the media disk, and served with a
//! year-long immutable cache header. Only listed widths and those two formats are accepted, so a
//! visitor can't make the server encode endless sizes; that's why the URLs needn't be signed. An image
//! with a crop or focal point carries `Media::framing_key` in its names, and only the current key is
//! accepted, so a changed crop makes new copies instead of serving the old ones.

use laravel::prelude::*;
use laravel::storage;

use crate::models::Media;
use crate::support::images::{self, LARGE, VariantFormat, WIDTHS};

pub async fn show(media: Media, Params((_, variant)): Params<(u64, String)>) -> laravel::Result<Response> {
    let Some((width, format)) = parse(&variant, &media) else {
        laravel::abort!(404);
    };

    let disk = storage::disk(&media.disk)?;
    let path = format!("media/{}/{variant}", media.directory);

    let bytes = match disk.exists(&path).await? {
        true => disk.get_with_limit(&path, 32 * 1024 * 1024).await?,
        false => {
            // The 1,600 px copy is plenty for the smaller widths and far quicker to decode.
            let source = match width <= LARGE {
                true => media.path("large"),
                false => media.path("original"),
            };
            let original = disk.get_with_limit(&source, 64 * 1024 * 1024).await?;
            let bytes = images::variant(original.to_vec(), width, format, media.crop()).await?;
            disk.put(&path, bytes.as_slice()).await?;
            bytes.into()
        }
    };

    let mime = match format {
        VariantFormat::Avif => "image/avif",
        VariantFormat::Original => media.mime.as_str(),
    };

    Ok(bytes
        .to_vec()
        .into_response()
        .with_header("content-type", mime)
        .with_header("cache-control", "public, max-age=31536000, immutable")
        .with_header("x-content-type-options", "nosniff"))
}

/// `w640.avif` → (640, Avif), for listed widths, the image's current framing key and its
/// own extension or `avif`.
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
        "avif" => Some((width, VariantFormat::Avif)),
        own if own == media.extension() => Some((width, VariantFormat::Original)),
        _ => None,
    }
}
