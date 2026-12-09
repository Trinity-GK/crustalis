//! Outgoing webhooks: every content change is POSTed as JSON to each active webhook, from the
//! queue, retried with backoff for about seven hours.
//!
//! Each delivery is signed like Stripe's: `X-CMS-Signature: t=<unix seconds>,v1=<hex>`, where the
//! hex is HMAC-SHA256 over `"{t}.{body}"` with the webhook's secret. Receivers recompute it and
//! refuse old timestamps, so a captured delivery can't be replayed later.
//!
//! The app must never become a way into the private network it runs in (SSRF): only `https://`
//! addresses are accepted, names are resolved by a resolver that drops private, loopback and other
//! internal addresses, IP literals are checked the same way, and redirects are not followed.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client::{self, reqwest};
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};
use laravel::validation::{Field, RuleError, ValidationRule};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::models::{Page, Webhook};

pub const SIGNATURE_HEADER: &str = "x-cms-signature";
pub const EVENT_HEADER: &str = "x-cms-event";

/// Tells every active webhook that `page` changed (`page.created`, `page.updated`, `page.deleted`,
/// `page.went_live`). Failures are reported, never passed on to the change that caused them.
pub async fn page_changed(event: &'static str, page: &Page) {
    if let Err(error) = send(event, page_data(page)).await {
        laravel::report(error);
    }
}

/// Queues one delivery of `event` per active webhook.
pub async fn send(event: &str, data: Value) -> laravel::Result<()> {
    let webhooks = Webhook::query().filter(Webhook::active.eq(true)).get().await?;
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
        .section::<crate::config::cms::Cms>()
        .site_url
        .clone()
        .unwrap_or_default();
    let url = page
        .is_live()
        .then(|| format!("{}{}", site.trim_end_matches('/'), page.url_in("", page.address())));

    json!({
        "page": {
            "id": page.id,
            "title": page.title,
            "content_type": crate::support::content_types::of(page).key,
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

/// The validation rule for a webhook's address: `#[validate(PublicHttpsUrl)]`.
pub struct PublicHttpsUrl;

impl ValidationRule for PublicHttpsUrl {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()).map(check_url) {
            Some(Err(reason)) => Err(field.reject(reason)),
            _ => Ok(()),
        }
    }
}

/// Why `url` may not receive webhooks, if it may not: it must be `https://` and not point at this
/// machine or a private network by name or by address.
pub fn check_url(url: &str) -> Result<(), &'static str> {
    let url = url::Url::parse(url.trim()).map_err(|_| "Enter a full https:// address.")?;
    if url.scheme() != "https" {
        return Err("Only https:// addresses are allowed.");
    }
    check_host(&url)
}

/// Whether `url` names a host on the public internet, by name or by address, without credentials.
pub fn check_host(url: &url::Url) -> Result<(), &'static str> {
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Leave the username and password out of the address.");
    }

    match url.host() {
        Some(url::Host::Domain(domain)) => {
            let domain = domain.trim_end_matches('.').to_ascii_lowercase();
            if domain == "localhost"
                || domain.ends_with(".localhost")
                || domain.ends_with(".internal")
                || !domain.contains('.')
            {
                return Err("This address points at this server or a private network.");
            }
            Ok(())
        }
        Some(url::Host::Ipv4(ip)) if is_public(IpAddr::V4(ip)) => Ok(()),
        Some(url::Host::Ipv6(ip)) if is_public(IpAddr::V6(ip)) => Ok(()),
        Some(_) => Err("This address points at this server or a private network."),
        None => Err("Enter a full https:// address."),
    }
}

/// Whether `ip` is an ordinary internet address: not loopback, private, link-local (cloud metadata
/// lives there), shared, reserved, multicast or documentation space.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => {
            if let Some(v4) = ip.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let first = ip.segments()[0];
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || (first & 0xfe00) == 0xfc00 // unique local
                || (first & 0xffc0) == 0xfe80 // link-local
                || (first == 0x2001 && ip.segments()[1] == 0x0db8) // documentation
                || (first == 0x0064 && ip.segments()[1] == 0xff9b)) // NAT64 of any IPv4
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        || (a == 100 && (64..128).contains(&b)) // shared address space (CGNAT)
        || (a == 198 && (b == 18 || b == 19)) // benchmarking
        || a >= 240)
}

/// Resolves names like the system does, then keeps only public addresses, so a name pointing (or
/// re-pointed after the address was checked) at an internal service can't be reached.
pub struct PublicOnly;

impl reqwest::dns::Resolve for PublicOnly {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();

            if addresses.is_empty() {
                return Err(format!("{host} has no public address").into());
            }

            let addresses: reqwest::dns::Addrs = Box::new(addresses.into_iter());
            Ok(addresses)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_1_only_public_https_addresses_are_accepted() {
        assert!(check_url("https://hooks.example.com/cms").is_ok());
        assert!(check_url("https://93.184.216.34/hook").is_ok());

        for url in [
            "http://hooks.example.com/cms",
            "ftp://hooks.example.com",
            "https://localhost/hook",
            "https://app.localhost/hook",
            "https://metadata.google.internal/",
            "https://redis/",
            "https://127.0.0.1/",
            "https://10.0.0.5/",
            "https://172.16.3.4/",
            "https://192.168.1.1/",
            "https://169.254.169.254/latest/meta-data",
            "https://100.64.0.1/",
            "https://0.0.0.0/",
            "https://[::1]/",
            "https://[fd00::1]/",
            "https://[fe80::1]/",
            "https://[::ffff:127.0.0.1]/",
            "https://[64:ff9b::a00:1]/",
            "https://user:pass@hooks.example.com/",
            "not a url",
        ] {
            assert!(check_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn hook_2_signatures_cover_the_timestamp_and_body() {
        let signature = signature("whsec_test", 1_700_000_000, r#"{"event":"page.updated"}"#);

        assert!(signature.starts_with("t=1700000000,v1="));
        assert_eq!(signature.len(), "t=1700000000,v1=".len() + 64);
        assert_ne!(
            signature,
            super::signature("whsec_test", 1_700_000_001, r#"{"event":"page.updated"}"#)
        );
        assert_ne!(
            signature,
            super::signature("whsec_other", 1_700_000_000, r#"{"event":"page.updated"}"#)
        );
    }
}
