//! Finding a place from an address, on the server only: visitors' browsers never ask a geocoder.
//! Nominatim by default, used within its policy (one request a second for the whole site, results
//! cached, the site named in the User-Agent); Photon or Google when staff choose them.

use laravel::cache::{self, LockTimeout};
use laravel::http::client;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use cms_kernel::modules::settings::ModuleSettings;

pub const NOMINATIM: &str = "https://nominatim.openstreetmap.org";
pub const PHOTON: &str = "https://photon.komoot.io";

/// A place a search found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "MapPlace")]
pub struct Place {
    pub name: String,
    pub address: String,
    pub lat: f64,
    pub lng: f64,
}

/// Up to five places for `query`, in `locale` where the geocoder knows it. Kept for 30 days, so
/// the same search asks the geocoder once.
pub async fn search(settings: &ModuleSettings, query: &str, locale: &str) -> laravel::Result<Vec<Place>> {
    let query = query.split_whitespace().collect::<Vec<_>>().join(" ");
    let provider = settings.text("geocoder").to_owned();
    if query.chars().count() < 3 || provider == "off" {
        return Ok(Vec::new());
    }
    let key = format!(
        "maps:geocode:{provider}:{locale}:{}",
        cms_kernel::support::fingerprint::sha256(query.to_lowercase())
    );
    let google_key = settings.secret("google_key");
    let photon = settings.text("photon").trim().trim_end_matches('/').to_owned();
    cache::remember(&key, 30.days(), async || match provider.as_str() {
        "google" => google(&query, locale, google_key.as_deref().unwrap_or_default()).await,
        "photon" => {
            one_a_second().await?;
            photon_search(if photon.is_empty() { PHOTON } else { &photon }, &query, locale).await
        }
        _ => {
            one_a_second().await?;
            nominatim(&query, locale).await
        }
    })
    .await
}

/// Waits until a second has passed since the site last asked a public geocoder. The lock is never
/// released, so it ends on its own a second later.
async fn one_a_second() -> laravel::Result<()> {
    match cache::lock("maps:geocoder", 1.seconds())?.block(5.seconds()).await {
        Ok(()) => Ok(()),
        Err(error) if error.is::<LockTimeout>() => laravel::abort!(429),
        Err(error) => Err(error),
    }
}

/// Who's asking, as Nominatim's policy wants: the site, not a person.
fn user_agent() -> String {
    let app = laravel::config().app.name.clone();
    format!("{app} (+{})", cms_kernel::support::seo::site_base())
}

async fn nominatim(query: &str, locale: &str) -> laravel::Result<Vec<Place>> {
    let response = client::get(format!("{NOMINATIM}/search"))
        .query([
            ("q", query),
            ("format", "jsonv2"),
            ("limit", "5"),
            ("accept-language", locale),
        ])
        .header("user-agent", user_agent())
        .timeout(10.seconds())
        .await?;
    if !response.successful() {
        return Ok(Vec::new());
    }
    let found: Vec<Value> = response.json().unwrap_or_default();
    Ok(found
        .iter()
        .filter_map(|hit| {
            let address = hit["display_name"].as_str()?.to_owned();
            let name = hit["name"].as_str().filter(|name| !name.is_empty()).map_or_else(
                || address.split(',').next().unwrap_or_default().trim().to_owned(),
                str::to_owned,
            );
            Some(Place {
                name,
                address,
                lat: hit["lat"].as_str()?.parse().ok()?,
                lng: hit["lon"].as_str()?.parse().ok()?,
            })
        })
        .collect())
}

async fn photon_search(base: &str, query: &str, locale: &str) -> laravel::Result<Vec<Place>> {
    // Photon speaks a few languages; it answers in the place's own otherwise.
    let lang = if ["en", "de", "fr"].contains(&locale) {
        locale
    } else {
        "default"
    };
    let response = client::get(format!("{base}/api/"))
        .query([("q", query), ("limit", "5"), ("lang", lang)])
        .header("user-agent", user_agent())
        .timeout(10.seconds())
        .await?;
    if !response.successful() {
        return Ok(Vec::new());
    }
    let found: Value = response.json().unwrap_or_default();
    Ok(found["features"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|feature| {
            let place = &feature["properties"];
            let part = |key: &str| place[key].as_str().filter(|text| !text.is_empty());
            let street = match (part("street"), part("housenumber")) {
                (Some(street), Some(number)) => Some(format!("{street} {number}")),
                (street, _) => street.map(str::to_owned),
            };
            let address: Vec<String> = [
                street,
                part("postcode").map(str::to_owned),
                part("city").map(str::to_owned),
                part("country").map(str::to_owned),
            ]
            .into_iter()
            .flatten()
            .collect();
            let coordinates = feature["geometry"]["coordinates"].as_array()?;
            Some(Place {
                name: part("name").map_or_else(|| address.first().cloned().unwrap_or_default(), str::to_owned),
                address: address.join(", "),
                lat: coordinates.get(1)?.as_f64()?,
                lng: coordinates.first()?.as_f64()?,
            })
        })
        .collect())
}

async fn google(query: &str, locale: &str, key: &str) -> laravel::Result<Vec<Place>> {
    if key.is_empty() {
        return Ok(Vec::new());
    }
    let response = client::get("https://maps.googleapis.com/maps/api/geocode/json")
        .query([("address", query), ("language", locale), ("key", key)])
        .timeout(10.seconds())
        .await?;
    let found: Value = response.json().unwrap_or_default();
    Ok(found["results"]
        .as_array()
        .into_iter()
        .flatten()
        .take(5)
        .filter_map(|hit| {
            let address = hit["formatted_address"].as_str()?.to_owned();
            Some(Place {
                name: address.split(',').next().unwrap_or_default().trim().to_owned(),
                address,
                lat: hit["geometry"]["location"]["lat"].as_f64()?,
                lng: hit["geometry"]["location"]["lng"].as_f64()?,
            })
        })
        .collect())
}
