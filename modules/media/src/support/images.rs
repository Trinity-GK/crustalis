//! Image processing for the media library. Every upload is decoded and re-encoded, which strips
//! EXIF/GPS metadata and rejects files that only claim to be images. Decoding is capped so a
//! "decompression bomb" can't exhaust memory, and runs on a blocking thread off the async runtime.

use std::io::Cursor;

use image::codecs::gif::GifEncoder;
use image::{DynamicImage, Frame, ImageFormat, ImageReader, Limits};

pub const MAX_DIMENSION: u32 = 12_000;
/// Decoded images take 3–4 bytes a pixel and re-encoding needs room for more, so the total is capped
/// too: 40 megapixels is a large photo, and keeps one upload well under 200 MB of memory.
pub const MAX_MEGAPIXELS: u64 = 40;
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
    /// A blurred stand-in shown until the image loads (see `placeholder`).
    pub placeholder: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("That image has too many pixels ({0}). The limit is {MAX_MEGAPIXELS} megapixels.")]
    TooManyPixels(String),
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
    if u64::from(width) * u64::from(height) > MAX_MEGAPIXELS * 1_000_000 {
        return Err(ImageError::TooManyPixels(format!("{width}×{height}")));
    }

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(256 * 1024 * 1024);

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
        placeholder: placeholder_of(&image)?,
    })
}

/// The widths `/img` serves (see `handlers::image_variants`): a fixed list, so each image has at most
/// a handful of variants to make and cache, however the URL is altered.
pub const WIDTHS: [u32; 7] = [320, 640, 960, 1280, 1600, 1920, 2560];

/// A variant's format: AVIF (smallest, slow to make and decode), lossy WebP (quick, and taken by
/// every current browser) or the upload's own format. `IMAGE_FORMATS` picks which are offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VariantFormat {
    Avif,
    Webp,
    Original,
}

/// The longest side of a placeholder: enough for a blur, small enough to inline in every page.
pub const PLACEHOLDER: u32 = 16;

/// A tiny JPEG of the image as a `data:` URI (a few hundred bytes), shown blurred until the real
/// image loads. A data URI rather than a style, so it works under the site's CSP (`img-src` allows
/// `data:`; inline styles aren't allowed) and is in the server-rendered HTML.
/// A crop applies first, so the placeholder matches the image as shown.
pub async fn placeholder(bytes: Vec<u8>, crop: Option<Crop>) -> Result<String, ImageError> {
    tokio::task::spawn_blocking(move || {
        let image = decode(&bytes)?;
        let image = match crop {
            Some(crop) => {
                let (left, top, width, height) = crop.pixels(image.width(), image.height());
                image.crop_imm(left, top, width, height)
            }
            None => image,
        };
        placeholder_of(&image)
    })
    .await
    .map_err(|_| ImageError::Unreadable)?
}

fn placeholder_of(image: &DynamicImage) -> Result<String, ImageError> {
    use base64::Engine;

    let tiny = DynamicImage::ImageRgb8(image.thumbnail(PLACEHOLDER, PLACEHOLDER).to_rgb8());
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 70)
        .encode_image(&tiny)
        .map_err(|_| ImageError::Unreadable)?;

    Ok(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// A stored image decoded with the same limits as uploads.
fn decode(bytes: &[u8]) -> Result<DynamicImage, ImageError> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(256 * 1024 * 1024);

    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ImageError::Unreadable)?;
    reader.limits(limits);
    reader.decode().map_err(|_| ImageError::Unreadable)
}

/// The part of an image staff chose to show, as percentages of the whole, so it fits the original
/// and its resized copies alike. The stored file is never cut; variants are cropped as they're made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The smallest crop, as a percentage of each side: anything less is a slip of the mouse.
pub const MIN_CROP: f64 = 1.0;

impl Crop {
    /// A crop inside the image whatever it's given: the corner within 0–99 %, the size at least
    /// `MIN_CROP` and no further than the far edge. `None` for values that aren't numbers.
    pub fn clamped(x: f64, y: f64, width: f64, height: f64) -> Option<Self> {
        if ![x, y, width, height].iter().all(|value| value.is_finite()) {
            return None;
        }

        let x = x.clamp(0.0, 100.0 - MIN_CROP);
        let y = y.clamp(0.0, 100.0 - MIN_CROP);

        Some(Self {
            x,
            y,
            width: width.clamp(MIN_CROP, 100.0 - x),
            height: height.clamp(MIN_CROP, 100.0 - y),
        })
    }

    /// Whether this is the whole image, so there's nothing to cut.
    pub fn is_whole(&self) -> bool {
        self.x <= 0.0 && self.y <= 0.0 && self.width >= 100.0 && self.height >= 100.0
    }

    /// The crop in pixels of an image `width`×`height`: (left, top, width, height), at least 1×1.
    pub fn pixels(&self, width: u32, height: u32) -> (u32, u32, u32, u32) {
        let scale = |percent: f64, of: u32| ((percent / 100.0) * f64::from(of)).round() as u32;
        let left = scale(self.x, width).min(width.saturating_sub(1));
        let top = scale(self.y, height).min(height.saturating_sub(1));

        (
            left,
            top,
            scale(self.width, width).clamp(1, width - left),
            scale(self.height, height).clamp(1, height - top),
        )
    }
}

/// `bytes` (an image already processed on upload), cut to `crop` if there is one, scaled down to
/// `width` (never up) and encoded as `format`. Decoding has the same limits as uploads; encoding
/// runs on a blocking thread.
pub async fn variant(
    bytes: Vec<u8>,
    width: u32,
    format: VariantFormat,
    crop: Option<Crop>,
) -> Result<Vec<u8>, ImageError> {
    tokio::task::spawn_blocking(move || variant_blocking(&bytes, width, format, crop))
        .await
        .map_err(|_| ImageError::Unreadable)?
}

fn variant_blocking(
    bytes: &[u8],
    width: u32,
    format: VariantFormat,
    crop: Option<Crop>,
) -> Result<Vec<u8>, ImageError> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(256 * 1024 * 1024);

    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ImageError::Unreadable)?;
    let source = reader.format().ok_or(ImageError::Unsupported)?;
    reader.limits(limits);
    let image = reader.decode().map_err(|_| ImageError::Unreadable)?;

    let image = match crop {
        Some(crop) => {
            let (left, top, crop_width, crop_height) = crop.pixels(image.width(), image.height());
            image.crop_imm(left, top, crop_width, crop_height)
        }
        None => image,
    };

    let image = match image.width() > width {
        true => image.resize(width, u32::MAX, image::imageops::FilterType::Lanczos3),
        false => image,
    };

    match format {
        VariantFormat::Original => encode(&image, source),
        VariantFormat::Webp => {
            // Quality 80: close to a JPEG at 85 in looks, at about two thirds of the size.
            let encoded = match image.color().has_alpha() {
                true => {
                    let rgba = image.to_rgba8();
                    webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height()).encode_simple(false, 80.0)
                }
                false => {
                    let rgb = image.to_rgb8();
                    webp::Encoder::from_rgb(rgb.as_raw(), rgb.width(), rgb.height()).encode_simple(false, 80.0)
                }
            };
            Ok(encoded.map_err(|_| ImageError::Unreadable)?.to_vec())
        }
        VariantFormat::Avif => {
            let mut bytes = Vec::new();
            // Speed 8 of 10 and quality 60: close to a JPEG at 80 in looks, at a fraction of the size,
            // and quick enough to make on the first request.
            let encoder = image::codecs::avif::AvifEncoder::new_with_speed_quality(&mut bytes, 8, 60);
            image
                .to_rgba8()
                .write_with_encoder(encoder)
                .map_err(|_| ImageError::Unreadable)?;
            Ok(bytes)
        }
    }
}

fn fit(image: &DynamicImage, max: u32) -> DynamicImage {
    if image.width() <= max && image.height() <= max {
        image.clone()
    } else {
        image.thumbnail(max, max)
    }
}

fn encode(image: &DynamicImage, format: ImageFormat) -> Result<Vec<u8>, ImageError> {
    let mut bytes = Vec::new();
    let mut writer = Cursor::new(&mut bytes);

    let written = match format {
        ImageFormat::Jpeg if !matches!(image, DynamicImage::ImageRgb8(_)) => {
            DynamicImage::ImageRgb8(image.to_rgb8()).write_to(&mut writer, format)
        }
        // The default GIF encoder quantizes at its slowest setting, which takes minutes on a large
        // image; the fastest setting is plenty for a re-encode...
        ImageFormat::Gif => GifEncoder::new_with_speed(&mut writer, 10).encode_frame(Frame::new(image.to_rgba8())),
        _ => image.write_to(&mut writer, format),
    };

    written.map_err(|_| ImageError::Unreadable)?;

    Ok(bytes)
}

/// Saves a processed image to the media disk (original, large and thumbnail) and the library. The
/// resized copies are left to `/img`, which makes each the first time a page asks for it: making
/// every width in every format here kept the server busy for seconds after each upload, mostly on
/// copies no page ever shows.
pub async fn store(
    processed: Processed,
    original_name: &str,
    alt: Option<String>,
    uploaded_by: Option<u64>,
) -> laravel::Result<crate::models::Media> {
    use laravel::model::create;

    let directory = laravel::str::Ulid::new().to_string().to_lowercase();
    let disk_name = laravel::config()
        .section::<cms_kernel::config::cms::Cms>()
        .media_disk
        .clone();
    let disk = laravel::storage::disk(&disk_name)?;

    for (variant, data) in [
        ("original", &processed.original),
        ("large", &processed.large),
        ("thumb", &processed.thumb),
    ] {
        disk.put(
            &format!("media/{directory}/{variant}.{}", processed.extension),
            data.as_slice(),
        )
        .await?;
    }

    let media = create!(crate::models::Media {
        uploaded_by,
        disk: &disk_name,
        directory: &directory,
        original_name,
        mime: processed.mime,
        size: i64::try_from(processed.original.len()).unwrap_or(i64::MAX),
        width: i32::try_from(processed.width).unwrap_or(i32::MAX),
        height: i32::try_from(processed.height).unwrap_or(i32::MAX),
        alt,
        placeholder: Some(processed.placeholder.clone()),
    })
    .await?;

    Ok(media)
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
    fn image_1_variants_scale_down_only_as_avif_or_lossy_webp() {
        let source = process_blocking(&png(1200, 600)).unwrap().original;

        let small =
            image::load_from_memory(&variant_blocking(&source, 320, VariantFormat::Original, None).unwrap()).unwrap();
        assert_eq!((small.width(), small.height()), (320, 160));

        let wide =
            image::load_from_memory(&variant_blocking(&source, 2560, VariantFormat::Original, None).unwrap()).unwrap();
        assert_eq!((wide.width(), wide.height()), (1200, 600));

        let avif = variant_blocking(&source, 640, VariantFormat::Avif, None).unwrap();
        assert_eq!(&avif[4..12], b"ftypavif");

        let webp = variant_blocking(&source, 640, VariantFormat::Webp, None).unwrap();
        assert_eq!((&webp[..4], &webp[8..12]), (&b"RIFF"[..], &b"WEBP"[..]));
        assert!(!webp.windows(4).any(|chunk| chunk == b"VP8L"), "lossy, not lossless");
        let webp = image::load_from_memory(&webp).unwrap();
        assert_eq!((webp.width(), webp.height()), (640, 320));
    }

    #[test]
    fn image_5_uploads_get_a_tiny_placeholder() {
        use base64::Engine;

        let processed = process_blocking(&png(2400, 1200)).unwrap();
        let data = processed.placeholder.strip_prefix("data:image/jpeg;base64,").unwrap();
        let bytes = base64::engine::general_purpose::STANDARD.decode(data).unwrap();
        let tiny = image::load_from_memory(&bytes).unwrap();

        assert_eq!((tiny.width(), tiny.height()), (16, 8));
        assert!(processed.placeholder.len() < 1_500, "{}", processed.placeholder.len());
    }

    #[test]
    fn image_4_variants_are_cut_to_the_crop() {
        let source = process_blocking(&png(1200, 600)).unwrap().original;
        let crop = Crop::clamped(25.0, 0.0, 50.0, 100.0);

        let cut = variant_blocking(&source, 2560, VariantFormat::Original, crop).unwrap();
        let cut = image::load_from_memory(&cut).unwrap();
        assert_eq!((cut.width(), cut.height()), (600, 600));

        let small = variant_blocking(&source, 320, VariantFormat::Original, crop).unwrap();
        let small = image::load_from_memory(&small).unwrap();
        assert_eq!((small.width(), small.height()), (320, 320));
    }

    #[test]
    fn image_4_crops_are_clamped_inside_the_image() {
        let crop = Crop::clamped(-20.0, 150.0, 500.0, 0.0).unwrap();
        assert_eq!((crop.x, crop.y, crop.width, crop.height), (0.0, 99.0, 100.0, 1.0));
        assert_eq!(Crop::clamped(80.0, 10.0, 50.0, 50.0).unwrap().width, 20.0);
        assert!(Crop::clamped(f64::NAN, 0.0, 10.0, 10.0).is_none());
        assert!(Crop::clamped(0.0, 0.0, f64::INFINITY, 10.0).is_none());
        assert_eq!(
            Crop::clamped(10.0, 20.0, 50.0, 40.0).unwrap().pixels(1000, 500),
            (100, 100, 500, 200)
        );
        assert_eq!(
            Crop::clamped(99.0, 99.0, 1.0, 1.0).unwrap().pixels(10, 10),
            (9, 9, 1, 1)
        );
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

    /// A PNG that is only a header claiming `width`×`height`, so the size check runs without
    /// allocating the image.
    fn png_header(width: u32, height: u32) -> Vec<u8> {
        fn crc32(bytes: &[u8]) -> u32 {
            let mut crc = !0u32;
            for &byte in bytes {
                crc ^= u32::from(byte);
                for _ in 0..8 {
                    crc = if crc & 1 == 1 {
                        (crc >> 1) ^ 0xEDB8_8320
                    } else {
                        crc >> 1
                    };
                }
            }
            !crc
        }

        let mut chunk = b"IHDR".to_vec();
        chunk.extend_from_slice(&width.to_be_bytes());
        chunk.extend_from_slice(&height.to_be_bytes());
        chunk.extend_from_slice(&[8, 2, 0, 0, 0]);

        let mut png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(&chunk);
        png.extend_from_slice(&crc32(&chunk).to_be_bytes());
        // An empty IDAT chunk, so the decoder finishes reading the header...
        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(b"IDAT");
        png.extend_from_slice(&crc32(b"IDAT").to_be_bytes());
        png
    }

    #[test]
    fn media_3_caps_total_pixels_before_decoding() {
        let result = process_blocking(&png_header(9_000, 9_000));
        assert!(
            matches!(result, Err(ImageError::TooManyPixels(_))),
            "{:?}",
            result.err()
        );
        assert!(matches!(
            process_blocking(&png_header(20_000, 100)),
            Err(ImageError::TooLarge(..))
        ));
    }

    #[test]
    fn media_3_gifs_are_re_encoded_quickly() {
        let image = DynamicImage::new_rgba8(1_200, 800);
        let mut gif = Vec::new();
        image.write_to(&mut Cursor::new(&mut gif), ImageFormat::Gif).unwrap();

        let started = std::time::Instant::now();
        let processed = process_blocking(&gif).unwrap();

        assert_eq!(processed.mime, "image/gif");
        assert!(image::load_from_memory(&processed.large).is_ok());
        assert!(started.elapsed().as_secs() < 10);
    }
}
