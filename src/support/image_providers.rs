//! Where resized media-library images come from, like @nuxt/image's providers. `local` resizes on
//! this server (`/img`, see `handlers::image_variants`); `imgproxy` and `cloudflare` hand the work to
//! an image service. Every URL is built here on the server, so imgproxy's signing key never reaches
//! the browser and nobody can make the proxy encode sizes the site doesn't offer.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use laravel::config::Section;
use sha2::Sha256;

use crate::models::Media;
use crate::support::images::{LARGE, VariantFormat};

#[derive(Debug, Clone, Section)]
pub struct ImageConfig {
    /// `local` (resized on this server), `imgproxy` or `cloudflare`. An unknown name or a missing
    /// setting falls back to `local`, with a warning at startup.
    #[env("IMAGE_PROVIDER", default = "local")]
    pub provider: String,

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
}

pub enum Provider {
    Local,
    Imgproxy { url: String, key: Vec<u8>, salt: Vec<u8> },
    Cloudflare { base: String },
}

impl ImageConfig {
    pub fn resolve(&self) -> Result<Provider, String> {
        match self.provider.trim() {
            "" | "local" => Ok(Provider::Local),
            "imgproxy" => {
                let url = self
                    .imgproxy_url
                    .as_deref()
                    .map(|url| url.trim().trim_end_matches('/'))
                    .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
                    .ok_or("IMAGE_PROVIDER=imgproxy needs IMGPROXY_URL (an http(s) address)")?;
                let hex = |value: &Option<String>, name: &str| {
                    value
                        .as_deref()
                        .and_then(|value| hex::decode(value.trim()).ok())
                        .filter(|bytes| !bytes.is_empty())
                        .ok_or(format!(
                            "IMAGE_PROVIDER=imgproxy needs {name}, hex-encoded as imgproxy's own"
                        ))
                };

                Ok(Provider::Imgproxy {
                    url: url.to_owned(),
                    key: hex(&self.imgproxy_key, "IMGPROXY_KEY")?,
                    salt: hex(&self.imgproxy_salt, "IMGPROXY_SALT")?,
                })
            }
            "cloudflare" => Ok(Provider::Cloudflare {
                base: self
                    .cloudflare_url
                    .as_deref()
                    .map(|url| url.trim().trim_end_matches('/').to_owned())
                    .unwrap_or_default(),
            }),
            other => Err(format!(
                "IMAGE_PROVIDER={other} isn't a provider: use local, imgproxy or cloudflare"
            )),
        }
    }

    /// The provider's origin when images come from another host, for the content security policy.
    pub fn origin(&self) -> Option<String> {
        match self.resolve().ok()? {
            Provider::Local => None,
            Provider::Imgproxy { url, .. } => crate::config::cms::origin(&url),
            Provider::Cloudflare { base } => crate::config::cms::origin(&base),
        }
    }
}

/// The URL of `media` scaled down (never up) to `width`, as `format`.
pub fn url(media: &Media, width: u32, format: VariantFormat) -> String {
    let provider = laravel::config().section::<ImageConfig>().resolve();
    let extension = match format {
        VariantFormat::Avif => "avif",
        VariantFormat::Original => media.extension(),
    };

    match provider.unwrap_or(Provider::Local) {
        Provider::Local => format!("/img/{}/w{width}.{extension}", media.id),
        Provider::Imgproxy { url, key, salt } => {
            let path = format!(
                "/rs:fit:{width}:0/{}.{extension}",
                URL_SAFE_NO_PAD.encode(absolute(&source(media, width)))
            );
            format!("{url}/{}{path}", sign(&key, &salt, &path))
        }
        Provider::Cloudflare { base } => {
            let format = match format {
                VariantFormat::Avif => ",format=avif",
                VariantFormat::Original => "",
            };
            let source = source(media, width);
            // On the same zone the source is a path; another zone needs the full address.
            let source = match base.is_empty() {
                true => source.trim_start_matches('/').to_owned(),
                false => absolute(&source),
            };
            format!("{base}/cdn-cgi/image/width={width},fit=scale-down{format}/{source}")
        }
    }
}

/// The stored copy to resize from: the 1,600 px one is plenty for smaller widths.
fn source(media: &Media, width: u32) -> String {
    let urls = media.urls();
    match width <= LARGE {
        true => urls.large,
        false => urls.original,
    }
}

/// Media on the local disk has relative URLs (`/storage/…`); an image service needs the full address.
fn absolute(url: &str) -> String {
    match url.starts_with('/') {
        true => format!("{}{url}", laravel::config().app.url.to_string().trim_end_matches('/')),
        false => url.to_owned(),
    }
}

fn sign(key: &[u8], salt: &[u8], path: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes keys of any length");
    mac.update(salt);
    mac.update(path.as_bytes());
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

/// The startup warning for a provider that can't be used, if any.
pub fn warning(config: &ImageConfig) -> Option<String> {
    config
        .resolve()
        .err()
        .map(|error| format!("{error}. Images are resized on this server until it's fixed."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(provider: &str) -> ImageConfig {
        ImageConfig {
            provider: provider.to_owned(),
            imgproxy_url: Some("https://images.example.com/".to_owned()),
            imgproxy_key: Some("736563726574".to_owned()),
            imgproxy_salt: Some("68656C6C6F".to_owned()),
            cloudflare_url: None,
        }
    }

    #[test]
    fn image_3_imgproxy_urls_are_signed_like_imgproxy_expects() {
        // imgproxy's documented example (docs.imgproxy.net/usage/signing_url): key `secret`, salt `hello`.
        let Provider::Imgproxy { key, salt, url } = config("imgproxy").resolve().unwrap() else {
            panic!("imgproxy");
        };
        let path = "/rs:fill:300:400:0/g:sm/aHR0cDovL2V4YW1w/bGUuY29tL2ltYWdl/cy9jdXJpb3NpdHku/anBn.png";

        assert_eq!(url, "https://images.example.com");
        assert_eq!(sign(&key, &salt, path), "oKfUtW34Dvo2BGQehJFR4Nr0_rIjOtdtzJ3QFsUcXH8");
    }

    #[test]
    fn image_3_a_provider_that_cant_work_falls_back_to_local() {
        let mut unsigned = config("imgproxy");
        unsigned.imgproxy_key = None;

        assert!(unsigned.resolve().is_err());
        assert!(warning(&unsigned).unwrap().contains("IMGPROXY_KEY"));
        assert!(config("imgix").resolve().is_err());
        assert!(matches!(config("").resolve(), Ok(Provider::Local)));
        assert!(warning(&config("local")).is_none());
        assert_eq!(
            config("imgproxy").origin().as_deref(),
            Some("https://images.example.com")
        );
        assert_eq!(config("cloudflare").origin(), None);
    }
}
