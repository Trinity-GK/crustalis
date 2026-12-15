//! Outgoing webhooks: every content change is POSTed as JSON to each active webhook, from the
//! queue, retried with backoff for about seven hours.
//!
//! Each delivery is signed like Stripe's: `X-CMS-Signature: t=<unix seconds>,v1=<hex>`, where the
//! hex is HMAC-SHA256 over `"{t}.{body}"` with the webhook's secret. Receivers recompute it and
//! refuse old timestamps, so a captured delivery can't be replayed later.
//!
//! Addresses are checked by the kernel's `support::public_urls` (no way into the private network),
//! and redirects are not followed.

use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client::{self, reqwest};
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};
use serde_json::{Value, json};
use sha2::Sha256;

use cms_kernel::support::public_urls::{PublicOnly, check_url};
use cms_module_pages::models::Page;

use crate::models::Webhook;

pub const SIGNATURE_HEADER: &str = "x-cms-signature";
pub const EVENT_HEADER: &str = "x-cms-event";

/// Tells every active webhook of the page's site that `page` changed (`page.created`, `page.updated`, `page.deleted`,
/// `page.went_live`). Failures are reported, never passed on to the change that caused them.
pub async fn page_changed(event: &'static str, page: &Page) {
    // The listeners stay registered while the module is switched off.
    if !crate::enabled() {
        return;
    }
    if let Err(error) = send(page.site_id, event, page_data(page)).await {
        laravel::report(error);
    }
}

/// Queues one delivery of `event` per active webhook of the site `site_id`.
pub async fn send(site_id: u64, event: &str, data: Value) -> laravel::Result<()> {
    let webhooks = Webhook::query()
        .filter(Webhook::site_id.eq(site_id) & Webhook::active.eq(true))
        .get()
        .await?;
    for webhook in webhooks {
        deliver(webhook, event, data.clone()).await?;
    }

    Ok(())
}

pub async fn deliver(webhook: Webhook, event: &str, data: Value) -> laravel::Result<()> {
    let body = json!({
        "id": laravel::str::uuid7().to_string(),
        "event": event,
        "created_at": laravel::now().timestamp().to_string(),
        "data": data,
    })
    .to_string();

    DeliverWebhook {
        webhook,
        event: event.to_owned(),
        body,
    }
    .dispatch()
    .await?;

    Ok(())
}

fn page_data(page: &Page) -> Value {
    let site = laravel::config()
        .section::<cms_kernel::config::cms::Cms>()
        .site_url
        .clone()
        .unwrap_or_default();
    let site = cms_kernel::support::sites::known_address(page.site_id).unwrap_or(site);
    let url = page
        .is_live()
        .then(|| format!("{}{}", site.trim_end_matches('/'), page.url_in("", page.address())));

    json!({
        "page": {
            "id": page.id,
            "title": page.title,
            "content_type": cms_module_pages::support::content_types::of(page).key,
            "slug": page.slug,
            "path": page.address(),
            "status": page.status,
            "live": page.is_live(),
            "trashed": page.is_trashed(),
            "published_at": page.published_at.map(|at| at.to_string()),
            "updated_at": page.updated_at.to_string(),
            "url": url,
        }
    })
}

#[derive(Queueable)]
pub struct DeliverWebhook {
    pub webhook: Webhook,
    pub event: String,
    pub body: String,
}

#[job(
    tries = 6,
    backoff = [30.seconds(), 2.minutes(), 10.minutes(), 1.hours(), 6.hours()],
    timeout = 1.minutes()
)]
impl DeliverWebhook {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let mut webhook = self.webhook;
        if !webhook.active {
            attempt.delete();
            return Ok(());
        }

        if let Err(reason) = check_url(&webhook.url) {
            record(&mut webhook, reason).await?;
            attempt.fail(laravel::Error::msg(reason));
            return Ok(());
        }

        let timestamp = laravel::now().timestamp().as_second();
        let response = client::post(&webhook.url)
            .header(EVENT_HEADER, &self.event)
            .header(SIGNATURE_HEADER, signature(&webhook.secret, timestamp, &self.body))
            .body(self.body, "application/json")
            .timeout(10.seconds())
            .configure_transport(|transport| {
                transport
                    .redirect(reqwest::redirect::Policy::none())
                    .dns_resolver(PublicOnly)
            })
            .await;

        match response {
            Ok(response) if response.successful() => {
                record(&mut webhook, response.status().as_str()).await?;
                Ok(())
            }
            Ok(response) => {
                record(&mut webhook, response.status().as_str()).await?;
                Err(laravel::Error::msg(format!("Webhook answered {}", response.status())))
            }
            Err(error) => {
                record(&mut webhook, "Couldn't connect").await?;
                Err(error.into())
            }
        }
    }
}

async fn record(webhook: &mut Webhook, status: &str) -> laravel::Result<()> {
    update!(webhook {
        last_status: Some(status.to_owned()),
        last_delivered_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(())
}

/// `t=<timestamp>,v1=<hex HMAC-SHA256 of "{t}.{body}">`.
pub fn signature(secret: &str, timestamp: i64, body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes keys of any length");
    mac.update(format!("{timestamp}.{body}").as_bytes());
    format!("t={timestamp},v1={}", hex::encode(mac.finalize().into_bytes()))
}
