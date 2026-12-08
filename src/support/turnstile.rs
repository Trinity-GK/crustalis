//! Optional Cloudflare Turnstile check for sign-up and the contact form, on top of the honeypot.
//! Off unless both `TURNSTILE_SITE_KEY` and `TURNSTILE_SECRET_KEY` are set. Once on it fails
//! closed: a missing token, a rejected one or an unreachable Cloudflare all turn the form away.
//! Checked in the handlers rather than as a field rule, because a token is single use and live
//! (precognitive) validation would spend it before the form is sent.

use laravel::http::client;
use laravel::prelude::*;
use serde::Deserialize;

use crate::config::cms::Cms;

pub const ORIGIN: &str = "https://challenges.cloudflare.com";
const VERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

/// The public site key the widget needs, when Turnstile is on.
pub fn site_key() -> Option<String> {
    let config = laravel::config();
    let cms = config.section::<Cms>();
    let site_key = cms
        .turnstile_site_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty())?;
    cms.turnstile_secret_key
        .as_deref()
        .is_some_and(|key| !key.trim().is_empty())
        .then(|| site_key.to_owned())
}

#[derive(Deserialize)]
struct Verdict {
    success: bool,
}

/// Whether the visitor passed the check, or Turnstile is off.
pub async fn passes(token: Option<&str>) -> bool {
    if site_key().is_none() {
        return true;
    }

    let Some(token) = token
        .map(str::trim)
        .filter(|token| !token.is_empty() && token.len() <= 2048)
    else {
        return false;
    };
    let secret = laravel::config()
        .section::<Cms>()
        .turnstile_secret_key
        .clone()
        .unwrap_or_default();

    let verdict = client::post(VERIFY_URL)
        .form([("secret", secret.trim()), ("response", token)])
        .timeout(5.seconds())
        .await
        .ok()
        .filter(|response| response.successful())
        .and_then(|response| response.json::<Verdict>().ok());

    match verdict {
        Some(verdict) => verdict.success,
        None => {
            tracing::warn!("Turnstile could not be reached, so the form was turned away");
            false
        }
    }
}
