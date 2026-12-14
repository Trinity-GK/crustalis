//! Image services that resize media-library images instead of this server, chosen with
//! `IMAGE_PROVIDER`: `imgproxy`, `cloudflare`, `imgix` and `bunny`. The kernel builds every image URL
//! on the server through these, so signing keys never reach the browser and nobody can make a
//! service encode sizes the site doesn't offer. Removed with `npm run module:remove image_providers`:
//! the site then resizes images itself.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use laravel::config::Section;
use md5::{Digest, Md5};
use sha2::Sha256;

use cms_kernel::config::cms::origin;
use cms_kernel::modules::{Extensions, Module};
use cms_module_media::hooks::{ImageProvider, MediaHooks, Resize};
use cms_module_media::support::image_providers::decimal;
use cms_module_media::support::images::VariantFormat;

pub static MODULE: ImageProviders = ImageProviders;

pub struct ImageProviders;

impl Module for ImageProviders {
    fn name(&self) -> &'static str {
        "image_providers"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn MediaHooks>(self);
    }
}

impl MediaHooks for ImageProviders {
    fn image_providers(&self) -> &'static [&'static dyn ImageProvider] {
        &[&Imgproxy, &Cloudflare, &Imgix, &Bunny]
    }
}

#[derive(Debug, Clone, Section)]
pub struct ImageServicesConfig {
    /// The imgproxy server, such as `https://images.example.com`.
    #[env("IMGPROXY_URL")]
    pub imgproxy_url: Option<String>,

    /// imgproxy's `IMGPROXY_KEY` and `IMGPROXY_SALT`, hex-encoded. Required: unsigned URLs would let
    /// anyone make the proxy encode any size of any image.
    #[env("IMGPROXY_KEY")]
    pub imgproxy_key: Option<String>,

    #[env("IMGPROXY_SALT")]
    pub imgproxy_salt: Option<String>,

    /// The Cloudflare zone that resizes images, such as `https://www.example.com`. Unset, the site's
    /// own zone does (`/cdn-cgi/image/…` on the same host).
    #[env("CLOUDFLARE_IMAGES_URL")]
    pub cloudflare_url: Option<String>,

    /// The imgix source's domain, such as `https://example.imgix.net`: a Web Folder source whose base
    /// is where media is served.
    #[env("IMGIX_URL")]
    pub imgix_url: Option<String>,

    /// The source's secure URL token. Required, like imgproxy's key.
    #[env("IMGIX_TOKEN")]
    pub imgix_token: Option<String>,

    /// A bunny.net pull zone with Bunny Optimizer on, whose origin is where media is served.
    #[env("BUNNY_URL")]
    pub bunny_url: Option<String>,
}

fn config() -> ImageServicesConfig {
    laravel::config().section::<ImageServicesConfig>().clone()
}

/// An `http(s)` address without its trailing slash.
fn address(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(|url| url.trim().trim_end_matches('/'))
        .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
        .map(str::to_owned)
}

fn hex(value: &Option<String>, name: &str) -> Result<Vec<u8>, String> {
    value
        .as_deref()
        .and_then(|value| hex::decode(value.trim()).ok())
        .filter(|bytes| !bytes.is_empty())
        .ok_or(format!(
            "IMAGE_PROVIDER=imgproxy needs {name}, hex-encoded as imgproxy's own"
        ))
}

/// imgproxy (imgproxy.net): signed URLs with the source's full address in base64.
pub struct Imgproxy;

impl Imgproxy {
    fn settings() -> Result<(String, Vec<u8>, Vec<u8>), String> {
        let config = config();
        let url =
            address(&config.imgproxy_url).ok_or("IMAGE_PROVIDER=imgproxy needs IMGPROXY_URL (an http(s) address)")?;
        Ok((
            url,
            hex(&config.imgproxy_key, "IMGPROXY_KEY")?,
            hex(&config.imgproxy_salt, "IMGPROXY_SALT")?,
        ))
    }
}

impl ImageProvider for Imgproxy {
    fn name(&self) -> &'static str {
        "imgproxy"
    }

    fn check(&self) -> Result<(), String> {
        Self::settings().map(|_| ())
    }

    fn url(&self, resize: &Resize) -> String {
        let Ok((url, key, salt)) = Self::settings() else {
            return String::new();
        };
        // imgproxy crops before it resizes, whatever the order here; `nowe` measures the offset from
        // the top-left corner. The focus point is its gravity for anything it fills.
        let crop = resize
            .crop()
            .map(|crop| format!("/c:{}:{}:nowe:{}:{}", crop.width, crop.height, crop.left, crop.top))
            .unwrap_or_default();
        let gravity = resize
            .focus()
            .map(|(x, y)| format!("/g:fp:{}:{}", decimal(x), decimal(y)))
            .unwrap_or_default();
        let path = format!(
            "{crop}/rs:fit:{}:0{gravity}/{}.{}",
            resize.width,
            URL_SAFE_NO_PAD.encode(resize.absolute_source()),
            resize.extension()
        );

        format!("{url}/{}{path}", sign_imgproxy(&key, &salt, &path))
    }

    fn origin(&self) -> Option<String> {
        origin(&Self::settings().ok()?.0)
    }
}

fn sign_imgproxy(key: &[u8], salt: &[u8], path: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes keys of any length");
    mac.update(salt);
    mac.update(path.as_bytes());
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

/// Cloudflare image transformations (`/cdn-cgi/image/…`), on the site's zone or another.
pub struct Cloudflare;

impl Cloudflare {
    fn base() -> String {
        config()
            .cloudflare_url
            .as_deref()
            .map(|url| url.trim().trim_end_matches('/').to_owned())
            .unwrap_or_default()
    }
}

impl ImageProvider for Cloudflare {
    fn name(&self) -> &'static str {
        "cloudflare"
    }

    fn url(&self, resize: &Resize) -> String {
        let base = Self::base();
        let mut options = format!("width={},fit=scale-down", resize.width);
        options.push_str(match resize.format {
            VariantFormat::Avif => ",format=avif",
            VariantFormat::Webp => ",format=webp",
            VariantFormat::Original => "",
        });
        // `trim` cuts pixels off each side (top;right;bottom;left) before resizing; `gravity` is the
        // focal point as fractions.
        if let Some(crop) = resize.crop() {
            let right = crop.source_width - crop.left - crop.width;
            let bottom = crop.source_height - crop.top - crop.height;
            options.push_str(&format!(",trim={};{right};{bottom};{}", crop.top, crop.left));
        }
        if let Some((x, y)) = resize.focus() {
            options.push_str(&format!(",gravity={}x{}", decimal(x), decimal(y)));
        }
        // On the same zone the source is a path; another zone needs the full address.
        let source = match base.is_empty() {
            true => resize.source().trim_start_matches('/').to_owned(),
            false => resize.absolute_source(),
        };

        format!("{base}/cdn-cgi/image/{options}/{source}")
    }

    fn origin(&self) -> Option<String> {
        origin(&Self::base())
    }
}

/// imgix (imgix.com): a Web Folder source over where media is served, with signed URLs.
pub struct Imgix;

impl Imgix {
    fn settings() -> Result<(String, String), String> {
        let config = config();
        let url = address(&config.imgix_url).ok_or("IMAGE_PROVIDER=imgix needs IMGIX_URL (an http(s) address)")?;
        let token = config
            .imgix_token
            .as_deref()
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .ok_or("IMAGE_PROVIDER=imgix needs IMGIX_TOKEN, the source's secure URL token")?;
        Ok((url, token.to_owned()))
    }
}

impl ImageProvider for Imgix {
    fn name(&self) -> &'static str {
        "imgix"
    }

    fn check(&self) -> Result<(), String> {
        Self::settings().map(|_| ())
    }

    fn url(&self, resize: &Resize) -> String {
        let Ok((url, token)) = Self::settings() else {
            return String::new();
        };
        // `rect` cuts the source before resizing; `fit=max` never scales up.
        let mut query = Vec::new();
        if let Some(crop) = resize.crop() {
            query.push(format!(
                "rect={},{},{},{}",
                crop.left, crop.top, crop.width, crop.height
            ));
        }
        query.push(format!("w={}", resize.width));
        query.push("fit=max".to_owned());
        match resize.format {
            VariantFormat::Avif => query.push("fm=avif".to_owned()),
            VariantFormat::Webp => query.push("fm=webp".to_owned()),
            VariantFormat::Original => {}
        }
        let path = resize.source_path();
        let query = format!("?{}", query.join("&"));

        format!("{url}{path}{query}&s={}", sign_imgix(&token, &path, &query))
    }

    fn origin(&self) -> Option<String> {
        origin(&Self::settings().ok()?.0)
    }
}

/// imgix's signature: the MD5 of the token, the path and the query (with its `?`), in hex.
fn sign_imgix(token: &str, path: &str, query: &str) -> String {
    hex::encode(Md5::digest(format!("{token}{path}{query}")))
}

/// Bunny Optimizer (bunny.net): a pull zone over where media is served, with query parameters.
pub struct Bunny;

impl Bunny {
    fn url() -> Result<String, String> {
        address(&config().bunny_url).ok_or("IMAGE_PROVIDER=bunny needs BUNNY_URL (an http(s) address)".to_owned())
    }
}

impl ImageProvider for Bunny {
    fn name(&self) -> &'static str {
        "bunny"
    }

    fn check(&self) -> Result<(), String> {
        Self::url().map(|_| ())
    }

    fn url(&self, resize: &Resize) -> String {
        let Ok(url) = Self::url() else {
            return String::new();
        };
        // `crop=width,height,x,y` is applied before resizing.
        let mut query = Vec::new();
        if let Some(crop) = resize.crop() {
            query.push(format!(
                "crop={},{},{},{}",
                crop.width, crop.height, crop.left, crop.top
            ));
        }
        query.push(format!("width={}", resize.width));
        match resize.format {
            VariantFormat::Avif => query.push("format=avif".to_owned()),
            VariantFormat::Webp => query.push("format=webp".to_owned()),
            VariantFormat::Original => {}
        }

        format!("{url}{}?{}", resize.source_path(), query.join("&"))
    }

    fn origin(&self) -> Option<String> {
        origin(&Self::url().ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_3_imgproxy_urls_are_signed_like_imgproxy_expects() {
        // imgproxy's documented example (docs.imgproxy.net/usage/signing_url): key `secret`, salt `hello`.
        let path = "/rs:fill:300:400:0/g:sm/aHR0cDovL2V4YW1w/bGUuY29tL2ltYWdl/cy9jdXJpb3NpdHku/anBn.png";

        assert_eq!(
            sign_imgproxy(b"secret", b"hello", path),
            "oKfUtW34Dvo2BGQehJFR4Nr0_rIjOtdtzJ3QFsUcXH8"
        );
    }

    #[test]
    fn image_9_imgix_urls_are_signed_like_imgix_expects() {
        // The MD5 of token, path and query, as in imgix's blueprint: lowercase hex, 32 characters.
        assert_eq!(sign_imgix("", "", ""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(
            sign_imgix("token", "/a.jpg", "?w=1"),
            sign_imgix("", "token/a.jpg", "?w=1"),
            "the token, path and query, in that order"
        );
    }
}
