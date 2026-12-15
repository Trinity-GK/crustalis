//! A member's avatar (PROFILE-4): any image they upload becomes a 256-pixel square WebP, made from
//! the decoded pixels, so nothing else in the file (location, camera, comments) is kept.

use std::io::Cursor;

use image::{DynamicImage, ImageReader, Limits};
use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;

use cms_kernel::config::cms::Cms;
use cms_kernel::models::User;

use crate::models::Profile;

/// The avatar's side, in pixels: twice what pages show, for sharp screens.
pub const SIDE: u32 = 256;
const MAX_DIMENSION: u32 = 12_000;
/// As for the media library's uploads: decoding more would hold hundreds of megabytes per upload.
const MAX_PIXELS: u64 = 40_000_000;

#[laravel::input]
#[validate(authenticated)]
pub struct Avatar {
    #[validate(required, max_kilobytes(5120))]
    pub avatar: UploadedFile,
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(input): Valid<Avatar>) -> laravel::Result<Redirect> {
    let Some(mut profile) = Profile::of(user.id).await? else {
        invalid!(avatar => "Save your profile first, then add a picture.");
    };
    let bytes = input.avatar.bytes().await?;
    let Ok(webp) = tokio::task::spawn_blocking(move || square_webp(&bytes)).await? else {
        invalid!(avatar => "That file isn't an image we can read: use a JPEG, PNG, GIF or WebP.");
    };

    let disk_name = laravel::config().section::<Cms>().media_disk.clone();
    let path = format!("profiles/{}.webp", laravel::str::Ulid::new().to_string().to_lowercase());
    storage::disk(&disk_name)?.put(&path, webp).await?;
    let old = (profile.avatar_disk.clone(), profile.avatar_path.clone());
    update!(profile {
        avatar_disk: Some(disk_name),
        avatar_path: Some(path),
    })
    .await?;
    remove_file(old).await;

    Ok(Redirect::back().with("status", "Picture saved."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    if let Some(mut profile) = Profile::of(user.id).await? {
        let old = (profile.avatar_disk.clone(), profile.avatar_path.clone());
        update!(profile {
            avatar_disk: None::<String>,
            avatar_path: None::<String>,
        })
        .await?;
        remove_file(old).await;
    }

    Ok(Redirect::back().with("status", "Picture removed."))
}

/// Deletes an avatar file that's no longer used. A file left behind is only wasted space, so a
/// failure is logged, never shown.
pub async fn remove_file((disk, path): (Option<String>, Option<String>)) {
    let (Some(disk), Some(path)) = (disk, path) else {
        return;
    };
    let deleted = match storage::disk(&disk) {
        Ok(disk) => disk.delete(&path).await,
        Err(error) => Err(error),
    };
    if let Err(error) = deleted {
        tracing::warn!(%error, path, "couldn't delete an old avatar");
    }
}

/// The middle square of the image, resized to `SIDE` and encoded as lossy WebP.
fn square_webp(bytes: &[u8]) -> Result<Vec<u8>, ()> {
    let (width, height) = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ())?
        .into_dimensions()
        .map_err(|_| ())?;
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(());
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(256 * 1024 * 1024);
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ())?;
    reader.limits(limits);
    let image = reader.decode().map_err(|_| ())?;

    let side = image.width().min(image.height());
    let square = image.crop_imm((image.width() - side) / 2, (image.height() - side) / 2, side, side);
    let square = match side > SIDE {
        true => square.resize_exact(SIDE, SIDE, image::imageops::FilterType::Lanczos3),
        false => square,
    };
    let rgba = DynamicImage::ImageRgba8(square.to_rgba8());
    let rgba = rgba.as_rgba8().ok_or(())?;
    let encoded = webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height())
        .encode_simple(false, 82.0)
        .map_err(|_| ())?;
    Ok(encoded.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = image::RgbImage::from_pixel(width, height, image::Rgb([200, 40, 40]));
        let mut bytes = Vec::new();
        DynamicImage::ImageRgb8(image)
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn avatars_are_small_webp_squares() {
        let webp = square_webp(&png(900, 400)).unwrap();
        let decoded = image::load_from_memory(&webp).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (SIDE, SIDE));
        assert_eq!(image::guess_format(&webp).unwrap(), image::ImageFormat::WebP);

        let small = image::load_from_memory(&square_webp(&png(40, 60)).unwrap()).unwrap();
        assert_eq!((small.width(), small.height()), (40, 40));
        assert!(square_webp(b"not an image").is_err());
    }
}
