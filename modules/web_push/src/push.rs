//! Sending a push: the message is encrypted for the browser (RFC 8291) and signed with the site's
//! VAPID key (RFC 8292), then posted to the browser's push service through the HTTP client, from
//! the queue, a batch of browsers to a job. A push service that answers 404 or 410 has dropped the
//! subscription, so it's removed.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use cms_kernel::support::public_urls::{self, PublicOnly};
use laravel::http::client::{self, reqwest};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use serde::{Deserialize, Serialize};
use web_push_native::jwt_simple::algorithms::{ECDSAP256PublicKeyLike, ES256KeyPair};
use web_push_native::p256::PublicKey;
use web_push_native::{Auth, WebPushBuilder};

use crate::WebPushConfig;
use crate::models::Subscription;

/// How many browsers one job pushes to.
pub const BATCH: usize = 100;

/// What the service worker shows (src/worker.js).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub title: String,
    pub body: String,
    /// Where a click goes, a full URL.
    pub url: Option<String>,
    /// A newer push with the same tag replaces the older one on screen.
    pub tag: String,
}

/// The site's VAPID key pair, from `WEB_PUSH_PUBLIC_KEY` and `WEB_PUSH_PRIVATE_KEY`.
pub struct Keys {
    pair: ES256KeyPair,
    pub public: String,
    contact: String,
}

impl Keys {
    /// `None` until both keys are set and belong together.
    pub fn configured() -> Option<Self> {
        let config = laravel::config();
        let push = config.section::<WebPushConfig>();
        let private = URL_SAFE_NO_PAD.decode(push.private_key.trim()).ok()?;
        let pair = ES256KeyPair::from_bytes(&private).ok()?;
        let public = URL_SAFE_NO_PAD.encode(pair.public_key().public_key().to_bytes_uncompressed());
        if public != push.public_key.trim() {
            return None;
        }
        let contact = match push.contact.trim() {
            "" => config.app.url.to_string().trim_end_matches('/').to_owned(),
            contact => contact.to_owned(),
        };

        Some(Self { pair, public, contact })
    }

    /// A new pair, as `web-push:keys` prints it: the public key, then the private one.
    pub fn generate() -> (String, String) {
        let pair = ES256KeyPair::generate();
        (
            URL_SAFE_NO_PAD.encode(pair.public_key().public_key().to_bytes_uncompressed()),
            URL_SAFE_NO_PAD.encode(pair.to_bytes()),
        )
    }
}

/// Whether a browser's keys can be pushed to: what the subscribe routes check before storing.
pub fn readable(p256dh: &str, auth: &str) -> bool {
    browser_keys(p256dh, auth).is_some()
}

fn browser_keys(p256dh: &str, auth: &str) -> Option<(PublicKey, Auth)> {
    let public = PublicKey::from_sec1_bytes(&URL_SAFE_NO_PAD.decode(p256dh.trim_end_matches('=')).ok()?).ok()?;
    let auth: Auth = URL_SAFE_NO_PAD
        .decode(auth.trim_end_matches('='))
        .ok()?
        .try_into()
        .ok()?;

    Some((public, auth))
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Sent,
    /// The push service no longer knows the subscription.
    Gone,
    Failed(String),
}

/// Pushes `message` to one browser.
pub async fn send(keys: &Keys, subscription: &Subscription, message: &Message) -> laravel::Result<Outcome> {
    let Some((public, auth)) = browser_keys(&subscription.p256dh, &subscription.auth) else {
        return Ok(Outcome::Gone);
    };
    let Ok(endpoint) = subscription.endpoint.parse::<http::Uri>() else {
        return Ok(Outcome::Gone);
    };
    // Checked again here, and names resolved to public addresses only: a subscription made before
    // the check, or a name that later points inside the private network, is never reached.
    if public_urls::check_url(&subscription.endpoint).is_err() {
        return Ok(Outcome::Gone);
    }
    let request = WebPushBuilder::new(endpoint, public, auth)
        .with_valid_duration(std::time::Duration::from_secs(24 * 60 * 60))
        .with_vapid(&keys.pair, &keys.contact)
        .build(serde_json::to_vec(message)?)
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    let mut pending = client::post(&subscription.endpoint)
        .timeout(10.seconds())
        .configure_transport(|transport| {
            transport
                .redirect(reqwest::redirect::Policy::none())
                .dns_resolver(PublicOnly)
        });
    for name in ["ttl", "content-encoding", "authorization"] {
        if let Some(value) = request.headers().get(name).and_then(|value| value.to_str().ok()) {
            pending = pending.header(name, value);
        }
    }
    let response = pending
        .header("urgency", "normal")
        .body(request.into_body(), "application/octet-stream")
        .await;

    Ok(match response {
        Ok(response) if response.successful() => Outcome::Sent,
        Ok(response) if matches!(response.status().as_u16(), 404 | 410) => Outcome::Gone,
        Ok(response) => Outcome::Failed(format!("the push service answered {}", response.status())),
        Err(error) => Outcome::Failed(error.to_string()),
    })
}

/// Pushes one message to a batch of browsers. Each is tried once: a push that fails is gone for
/// that browser, so a retry would only repeat it to the others.
#[derive(Queueable)]
pub struct SendPushes {
    pub ids: Vec<u64>,
    pub message: String,
}

#[job(tries = 1, timeout = 5.minutes())]
impl SendPushes {
    async fn handle(self) -> laravel::Result<()> {
        let Some(keys) = Keys::configured() else {
            return Ok(());
        };
        let message: Message = serde_json::from_str(&self.message)?;
        let subscriptions = Subscription::query()
            .filter(Subscription::id.is_in(self.ids))
            .get()
            .await?;

        let mut sent = Vec::new();
        for subscription in subscriptions {
            match send(&keys, &subscription, &message).await? {
                Outcome::Sent => sent.push(subscription.id),
                Outcome::Gone => {
                    Subscription::query()
                        .filter(Subscription::id.eq(subscription.id))
                        .delete()
                        .await?;
                }
                Outcome::Failed(reason) => {
                    tracing::warn!(subscription = subscription.id, %reason, "a browser notification wasn't delivered");
                }
            }
        }
        if !sent.is_empty() {
            Subscription::query()
                .filter(Subscription::id.is_in(sent))
                .update()
                .last_sent_at(Some(laravel::now().timestamp()))
                .await?;
        }

        Ok(())
    }
}

/// Queues `message` to the browsers `ids`, `BATCH` to a job.
pub async fn queue(ids: &[u64], message: &Message) -> laravel::Result<()> {
    let message = serde_json::to_string(message)?;
    for batch in ids.chunks(BATCH) {
        SendPushes {
            ids: batch.to_vec(),
            message: message.clone(),
        }
        .dispatch()
        .await?;
    }

    Ok(())
}
