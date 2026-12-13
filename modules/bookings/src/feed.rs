//! `/bookings/calendar.ics?k=…`: the site's bookings as a private calendar staff subscribe to in
//! their calendar app. The address is signed with the app key; anyone who has it can read the
//! bookings, so it's shown only to staff who manage bookings.

use std::collections::HashMap;

use hmac::{Hmac, KeyInit, Mac};
use laravel::config::app::App;
use laravel::http::Response;
use laravel::prelude::*;
use laravel::time::ToSpan;
use sha2::Sha256;

use cms_kernel::support::{seo, sites};

use crate::calendar;
use crate::models::{Booking, Service};

#[laravel::query]
pub struct Key {
    k: String,
}

pub async fn show(Query(key): Query<Key>) -> laravel::Result<Response> {
    let site = sites::current_id();
    let signature = hex::decode(&key.k).unwrap_or_default();
    if !keys()
        .iter()
        .any(|secret| mac(secret, site).verify_slice(&signature).is_ok())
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
pub fn url() -> Option<String> {
    let key = keys().into_iter().next()?;
    let signature = hex::encode(mac(&key, sites::current_id()).finalize().into_bytes());
    Some(format!(
        "{}/bookings/calendar.ics?k={signature}",
        seo::site_base().trim_end_matches('/')
    ))
}

fn mac(key: &[u8], site: u64) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(format!("bookings-feed|{site}").as_bytes());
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
