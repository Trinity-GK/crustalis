//! `/qr.svg?to=…&k=…`: the picture of a `qr` block's code. Blocks can't hold the SVG itself (the
//! page sanitizer drops it), so they link here, signed with the app key: the site draws codes only
//! for links its own pages hold, and is no open QR service for anyone's link.

use hmac::{Hmac, KeyInit, Mac};
use laravel::config::app::App;
use laravel::http::Response;
use laravel::prelude::*;
use sha2::Sha256;

use crate::drawing;

#[laravel::query]
pub struct Signed {
    to: String,
    k: String,
}

pub async fn show(Query(signed): Query<Signed>) -> laravel::Result<Response> {
    if !keys().iter().any(|key| {
        mac(key, &signed.to)
            .verify_slice(&hex::decode(&signed.k).unwrap_or_default())
            .is_ok()
    }) {
        laravel::abort!(403);
    }
    let Some(svg) = drawing::svg(&signed.to) else {
        laravel::abort!(404);
    };

    Ok(svg
        .into_response()
        .with_header("content-type", "image/svg+xml")
        .with_header("cache-control", "public, max-age=86400"))
}

/// The picture's address for `link`; `None` without an app key.
pub fn src(link: &str) -> Option<String> {
    let key = keys().into_iter().next()?;
    let signature = hex::encode(mac(&key, link).finalize().into_bytes());

    Some(format!("/qr.svg?to={}&k={signature}", crate::codes::encode(link)))
}

fn mac(key: &[u8], link: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(b"qr-block|");
    mac.update(link.as_bytes());
    mac
}

fn keys() -> Vec<Vec<u8>> {
    let config = laravel::config();
    let app = config.section::<App>();
    app.key
        .iter()
        .chain(app.previous_keys.iter())
        .filter(|key| !key.is_empty())
        .map(|key| key.as_bytes().to_vec())
        .collect()
}
