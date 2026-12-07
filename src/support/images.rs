//! Image processing for the media library. Every upload is decoded and re-encoded, which strips
//! EXIF/GPS metadata and rejects files that only claim to be images. Decoding is capped so a
//! "decompression bomb" can't exhaust memory, and runs on a blocking thread off the async runtime.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, ImageReader, Limits};

pub const MAX_DIMENSION: u32 = 12_000;
pub const THUMB: u32 = 400;
pub const LARGE: u32 = 1_600;

pub struct Processed {
    pub mime: &'static str,
    pub extension: &'static str,
    pub width: u32,
    pub height: u32,
    pub original: Vec<u8>,
    pub large: Vec<u8>,
    pub thumb: Vec<u8>,
}

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("Upload a JPEG, PNG, GIF or WebP image.")]
    Unsupported,
    #[error("That image is too large ({0}×{1}). The limit is {MAX_DIMENSION} pixels on each side.")]
    TooLarge(u32, u32),
    #[error("That file isn't a readable image.")]
    Unreadable,
}

pub async fn process(bytes: Vec<u8>) -> Result<Processed, ImageError> {
    tokio::task::spawn_blocking(move || process_blocking(&bytes))
        .await
        .map_err(|_| ImageError::Unreadable)?
}

fn process_blocking(bytes: &[u8]) -> Result<Processed, ImageError> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ImageError::Unreadable)?;

    let format = match reader.format() {
        Some(format @ (ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::Gif | ImageFormat::WebP)) => format,
        _ => return Err(ImageError::Unsupported),
    };

    let (width, height) = reader.into_dimensions().map_err(|_| ImageError::Unreadable)?;
    if width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(ImageError::TooLarge(width, height));
    }

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(512 * 1024 * 1024);

    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits);
    let image = reader.decode().map_err(|_| ImageError::Unreadable)?;

    // WebP re-encodes as PNG (the encoder here is lossless-only) and GIF keeps its first frame...
    let (out_format, mime, extension) = match format {
        ImageFormat::Jpeg => (ImageFormat::Jpeg, "image/jpeg", "jpg"),
        ImageFormat::Gif => (ImageFormat::Gif, "image/gif", "gif"),
        _ => (ImageFormat::Png, "image/png", "png"),
    };

    Ok(Processed {
        mime,
        extension,
        width,
        height,
        original: encode(&image, out_format)?,
        large: encode(&fit(&image, LARGE), out_format)?,
        thumb: encode(&fit(&image, THUMB), out_format)?,
    })
}

fn fit(image: &DynamicImage, max: u32) -> DynamicImage {
    if image.width() <= max && image.height() <= max {
        image.clone()
    } else {
        image.thumbnail(max, max)
    }
}

fn encode(image: &DynamicImage, format: ImageFormat) -> Result<Vec<u8>, ImageError> {
    let image = match format {
        ImageFormat::Jpeg => DynamicImage::ImageRgb8(image.to_rgb8()),
        _ => image.clone(),
    };

    let mut bytes = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut bytes), format)
        .map_err(|_| ImageError::Unreadable)?;

    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = DynamicImage::new_rgb8(width, height);
        let mut bytes = Vec::new();
        image.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png).unwrap();
        bytes
    }

    #[test]
    fn media_2_resizes_into_variants() {
        let processed = process_blocking(&png(2400, 1200)).unwrap();

        let thumb = image::load_from_memory(&processed.thumb).unwrap();
        let large = image::load_from_memory(&processed.large).unwrap();

        assert_eq!((processed.width, processed.height), (2400, 1200));
        assert_eq!((thumb.width(), thumb.height()), (400, 200));
        assert_eq!((large.width(), large.height()), (1600, 800));
    }

    #[test]
    fn media_1_rejects_files_that_are_not_images() {
        assert!(matches!(
            process_blocking(b"<svg onload=alert(1)>"),
            Err(ImageError::Unsupported)
        ));
        assert!(matches!(
            process_blocking(b"GIF89a garbage"),
            Err(ImageError::Unreadable)
        ));
    }
}
