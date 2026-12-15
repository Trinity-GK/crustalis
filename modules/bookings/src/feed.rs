//! `/bookings/calendar.ics?k=…`: the site's bookings as a private calendar staff subscribe to in
//! their calendar app. The address is signed with the app key; anyone who has it can read the
//! bookings, so it's shown only to staff who manage bookings, and they can make a new one, which
//! ends the old (`renew`), when someone who had it leaves.

use std::collections::HashMap;

use hmac::{Hmac, KeyInit, Mac};
use laravel::config::app::App;
use laravel::http::Response;
use laravel::prelude::*;
use laravel::time::ToSpan;
use sha2::Sha256;

use cms_kernel::support::{seo, settings, sites};

use crate::calendar;
use crate::models::{Booking, Service};

#[laravel::query]
pub struct Key {
    k: String,
}

pub async fn show(Query(key): Query<Key>) -> laravel::Result<Response> {
    let site = sites::current_id();
    let version = version().await?;
    let signature = hex::decode(&key.k).unwrap_or_default();
    if !keys()
        .iter()
        .any(|secret| mac(secret, site, &version).verify_slice(&signature).is_ok())
    {
        laravel::abort!(403);
    }
    let services: HashMap<u64, Service> = Service::on_site()
        .get()
        .await?
        .into_iter()
        .map(|service| (service.id, service))
        .collect();
    let since = laravel::now()
        .timestamp()
        .checked_sub((30 * 24).hours())
        .unwrap_or(laravel::now().timestamp());
    let bookings: Vec<_> = Booking::on_site()
        .filter(Booking::held_from.is_not_null() & Booking::starts_at.ge(since))
        .order_by(Booking::starts_at.asc())
        .limit(2000)
        .get()
        .await?
        .into_iter()
        .filter_map(|booking| services.get(&booking.service_id).map(|service| (booking, service)))
        .collect();
    let host = crate::site::host();
    let name = cms_kernel::support::settings::current().await?.site_name.clone();

    Ok(calendar::feed(&format!("{name}: bookings"), &host, &bookings)
        .into_response()
        .with_header("content-type", "text/calendar; charset=utf-8")
        .with_header("cache-control", "private, no-store"))
}

/// The feed's address on this site; `None` without an app key.
pub async fn url() -> laravel::Result<Option<String>> {
    let Some(key) = keys().into_iter().next() else {
        return Ok(None);
    };
    let signature = hex::encode(
        mac(&key, sites::current_id(), &version().await?)
            .finalize()
            .into_bytes(),
    );
    Ok(Some(format!(
        "{}/bookings/calendar.ics?k={signature}",
        seo::site_base().trim_end_matches('/')
    )))
}

/// Gives the site's feed a new address; the old one stops working.
pub async fn renew() -> laravel::Result<()> {
    settings::put(VERSION_KEY, &laravel::str::random(16)).await
}

const VERSION_KEY: &str = "bookings.feed_version";

/// Which of the site's addresses is current: empty until staff first make a new one.
async fn version() -> laravel::Result<String> {
    let value: Option<String> = settings::on_site()
        .filter(laravel::db::col("key").eq(VERSION_KEY))
        .value("value")
        .await?;
    Ok(value.unwrap_or_default())
}

fn mac(key: &[u8], site: u64, version: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    // The first address has no version, so it's the one sites had before addresses could be renewed.
    match version {
        "" => mac.update(format!("bookings-feed|{site}").as_bytes()),
        version => mac.update(format!("bookings-feed|{site}|{version}").as_bytes()),
    }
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
