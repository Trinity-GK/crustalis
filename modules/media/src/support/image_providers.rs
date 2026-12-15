//! Where resized media-library images come from, like @nuxt/image's providers. `local` resizes on
//! this server (`/img`, see `handlers::image_variants`); modules add image services
//! ([`MediaHooks::image_providers`](crate::hooks::MediaHooks::image_providers)), such as the
//! image_providers module's imgproxy, Cloudflare, imgix and Bunny Optimizer. Every URL is built here
//! on the server, so a service's signing key never reaches the browser and nobody can make it encode
//! sizes the site doesn't offer.

use laravel::config::Section;

use crate::models::Media;
use crate::support::images::{LARGE, VariantFormat};

#[derive(Debug, Clone, Section)]
pub struct ImageConfig {
    /// `local` (resized on this server) or the name of a provider an installed module adds. An
    /// unknown name, or a provider whose settings can't work, falls back to `local` with a warning
    /// at startup.
    #[env("IMAGE_PROVIDER", default = "local")]
    pub provider: String,

    /// The formats offered ahead of the upload's own: `webp`, `avif`, both (`avif,webp`: AVIF for
    /// browsers that take it, WebP for the rest) or `none`. AVIF is smaller but slower to make and to
    /// decode; WebP decodes quickly and every current browser takes it.
    #[env("IMAGE_FORMATS", default = "webp")]
    pub formats: String,
}

/// An image service that resizes media-library images, added by a module.
pub trait ImageProvider: Send + Sync {
    /// What `IMAGE_PROVIDER` names it by.
    fn name(&self) -> &'static str;

    /// Why the provider can't work with the current settings, such as a missing key. The site then
    /// resizes images itself and warns at startup.
    fn check(&self) -> Result<(), String> {
        Ok(())
    }

    /// The URL of the image `resize` describes.
    fn url(&self, resize: &Resize) -> String;

    /// The service's origin when images come from another host, for the content security policy.
    fn origin(&self) -> Option<String> {
        None
    }
}

/// One resized copy of a media-library image: what a provider needs to build its URL.
pub struct Resize<'a> {
    pub media: &'a Media,
    /// Scale down (never up) to this width.
    pub width: u32,
    pub format: VariantFormat,
}

/// The part of the source a provider cuts out before resizing, in pixels of the source it resizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CropPixels {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    /// The size of the source the pixels are measured in.
    pub source_width: u32,
    pub source_height: u32,
}

impl Resize<'_> {
    /// The file extension of the copy: the format's, or the upload's own.
    pub fn extension(&self) -> &str {
        match self.format {
            VariantFormat::Avif => "avif",
            VariantFormat::Webp => "webp",
            VariantFormat::Original => self.media.extension(),
        }
    }

    /// The stored copy to resize from, as stored (a path on this site, or a full address on a CDN):
    /// the 1,600 px one is plenty for smaller widths.
    pub fn source(&self) -> String {
        let urls = self.media.urls();
        match self.width <= LARGE {
            true => urls.large,
            false => urls.original,
        }
    }

    /// The source as a full address, for services that fetch it from another host.
    pub fn absolute_source(&self) -> String {
        absolute(&self.source())
    }

    /// The source's path (`/storage/media/…`), for services whose origin is the site or the media CDN.
    pub fn source_path(&self) -> String {
        let source = self.source();
        match source.split_once("://") {
            Some((_, rest)) => rest
                .find('/')
                .map_or_else(|| "/".to_owned(), |slash| rest[slash..].to_owned()),
            None => source,
        }
    }

    /// The editor's crop, if any.
    pub fn crop(&self) -> Option<CropPixels> {
        let crop = self.media.crop()?;
        let (source_width, source_height) = source_size(self.media, self.width);
        let (left, top, width, height) = crop.pixels(source_width, source_height);

        Some(CropPixels {
            left,
            top,
            width,
            height,
            source_width,
            source_height,
        })
    }

    /// The focal point within the crop as fractions across and down, when the editor set one.
    pub fn focus(&self) -> Option<(f64, f64)> {
        (self.media.focal_x.is_some() || self.media.focal_y.is_some()).then(|| self.media.focus())
    }
}

/// The provider `IMAGE_PROVIDER` names: `None` for `local`, or why it can't be used.
pub fn provider() -> Result<Option<&'static dyn ImageProvider>, String> {
    resolve(&laravel::config().section::<ImageConfig>().provider)
}

fn resolve(name: &str) -> Result<Option<&'static dyn ImageProvider>, String> {
    let name = name.trim();
    if name.is_empty() || name == "local" {
        return Ok(None);
    }

    let providers = || {
        crate::hooks::of(cms_kernel::modules::installed())
            .into_iter()
            .flat_map(|(_, hooks)| hooks.image_providers().iter().copied())
    };
    match providers().find(|provider| provider.name() == name) {
        Some(provider) => provider.check().map(|()| Some(provider)),
        None => {
            let known: Vec<&str> = std::iter::once("local")
                .chain(providers().map(|provider| provider.name()))
                .collect();
            Err(format!(
                "IMAGE_PROVIDER={name} isn't a provider: use {}",
                known.join(", ")
            ))
        }
    }
}

/// Whether images are resized on this server (`local`, or a provider that can't be used).
pub fn is_local() -> bool {
    !matches!(provider(), Ok(Some(_)))
}

impl ImageConfig {
    /// The formats from `IMAGE_FORMATS`, AVIF first: a browser takes the first `<source>` it supports,
    /// so the smaller AVIF must come before WebP to be used at all.
    pub fn formats(&self) -> Result<Vec<VariantFormat>, String> {
        let mut formats = Vec::new();
        for name in self.formats.split(',').map(str::trim).filter(|name| !name.is_empty()) {
            match name.to_ascii_lowercase().as_str() {
                "avif" => formats.push(VariantFormat::Avif),
                "webp" => formats.push(VariantFormat::Webp),
                "none" => {}
                _ => return Err(format!("IMAGE_FORMATS={} isn't a list of avif and webp", self.formats)),
            }
        }
        formats.sort_by_key(|format| *format != VariantFormat::Avif);
        formats.dedup();

        Ok(formats)
    }

    /// The provider's origin when images come from another host, for the content security policy.
    pub fn origin(&self) -> Option<String> {
        resolve(&self.provider).ok().flatten()?.origin()
    }
}

/// The URL of `media` scaled down (never up) to `width`, as `format`.
pub fn url(media: &Media, width: u32, format: VariantFormat) -> String {
    let resize = Resize { media, width, format };

    match provider() {
        Ok(Some(provider)) => provider.url(&resize),
        _ => match media.framing_key() {
            Some(key) => format!("/img/{}/w{width}-{key}.{}", media.directory, resize.extension()),
            None => format!("/img/{}/w{width}.{}", media.directory, resize.extension()),
        },
    }
}

/// The size of the copy `Resize::source` picks: the large one is the original fitted inside `LARGE`.
fn source_size(media: &Media, width: u32) -> (u32, u32) {
    let original_width = u32::try_from(media.width.max(1)).unwrap_or(1);
    let original_height = u32::try_from(media.height.max(1)).unwrap_or(1);
    if width > LARGE {
        return (original_width, original_height);
    }

    let scale = (f64::from(LARGE) / f64::from(original_width.max(original_height))).min(1.0);
    let fit = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    (fit(original_width), fit(original_height))
}

/// A fraction with at most three places and no trailing zeros: `0.3`, `0.125`, `1`.
pub fn decimal(value: f64) -> String {
    let text = format!("{:.3}", value.clamp(0.0, 1.0));
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Media on the local disk has relative URLs (`/storage/…`); an image service needs the full address.
pub fn absolute(url: &str) -> String {
    match url.starts_with('/') {
        true => format!("{}{url}", laravel::config().app.url.to_string().trim_end_matches('/')),
        false => url.to_owned(),
    }
}

/// The formats offered for every converted image (see `ImageConfig::formats`), WebP alone if the
/// setting can't be read.
pub fn formats() -> Vec<VariantFormat> {
    laravel::config()
        .section::<ImageConfig>()
        .formats()
        .unwrap_or_else(|_| vec![VariantFormat::Webp])
}

/// The startup warnings for image settings that can't be used.
pub fn warnings(config: &ImageConfig) -> Vec<String> {
    let provider = resolve(&config.provider)
        .err()
        .map(|error| format!("{error}. Images are resized on this server until it's fixed."));
    let formats = config
        .formats()
        .err()
        .map(|error| format!("{error}. Images are offered as WebP until it's fixed."));

    provider.into_iter().chain(formats).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(formats: &str) -> ImageConfig {
        ImageConfig {
            provider: "local".to_owned(),
            formats: formats.to_owned(),
        }
    }

    #[test]
    fn image_3_decimals_are_short() {
        assert_eq!(decimal(0.3), "0.3");
        assert_eq!(decimal(0.125), "0.125");
        assert_eq!(decimal(1.0), "1");
        assert_eq!(decimal(2.0), "1");
    }

    #[test]
    fn image_8_formats_come_from_image_formats_avif_first() {
        let formats = |value: &str| config(value).formats();

        assert_eq!(formats("webp"), Ok(vec![VariantFormat::Webp]));
        assert_eq!(
            formats(" WebP, avif ,webp"),
            Ok(vec![VariantFormat::Avif, VariantFormat::Webp])
        );
        assert_eq!(formats("avif"), Ok(vec![VariantFormat::Avif]));
        assert_eq!(formats("none"), Ok(vec![]));
        assert_eq!(formats(""), Ok(vec![]));
        assert!(formats("jpegxl").is_err());
        assert!(warnings(&config("png"))[0].contains("IMAGE_FORMATS"));
    }
}
