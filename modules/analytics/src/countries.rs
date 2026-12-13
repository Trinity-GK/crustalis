//! Visitors' countries from a local IP database, so no address leaves the server or is kept: a
//! view keeps only the two-letter country code. DB-IP's free country database is used by default
//! (CC BY 4.0, no key); MaxMind GeoLite2 once an account and licence key are set. `analytics:geoip`
//! fetches it, daily on a schedule, when the copy is missing or a month old. Lookups read it from
//! memory and pick up a new copy within a few minutes, in every process.

use std::io::Read;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime};

use laravel::http::client;
use laravel::prelude::*;
use maxminddb::{PathElement, Reader};
use serde::Serialize;
use ts_rs::TS;

use crate::page_views::AnalyticsConfig;

/// Where the country database comes from, which the overview credits as its licence asks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "AnalyticsCountrySource")]
pub enum Source {
    DbIp,
    MaxMind,
}

/// The largest database accepted, unpacked; the country files are well under this.
const MOST_BYTES: u64 = 256 * 1024 * 1024;
/// A copy younger than this isn't fetched again.
const FRESH: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How often a process checks whether the file was replaced.
const RECHECK: Duration = Duration::from_secs(5 * 60);

struct Loaded {
    path: PathBuf,
    modified: Option<SystemTime>,
    checked: Instant,
    reader: Option<Arc<Reader<Vec<u8>>>>,
}

static LOADED: RwLock<Option<Loaded>> = RwLock::new(None);

fn config() -> AnalyticsConfig {
    laravel::config().section::<AnalyticsConfig>().clone()
}

/// The source in use: MaxMind once both its account and key are set.
pub fn source() -> Option<Source> {
    let config = config();
    if !config.countries {
        return None;
    }

    Some(
        match config.maxmind_account_id.is_empty() || config.maxmind_license_key.is_empty() {
            true => Source::DbIp,
            false => Source::MaxMind,
        },
    )
}

pub fn database() -> PathBuf {
    PathBuf::from(config().geoip_database)
}

/// The visitor's country, like `NL`, or `None` without a database or for a private address.
pub fn of(ip: IpAddr) -> Option<String> {
    source()?;
    let reader = reader()?;
    let result = reader.lookup(ip).ok()?;
    let code: &str = result
        .decode_path(&[PathElement::Key("country"), PathElement::Key("iso_code")])
        .ok()??;

    (code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_alphabetic())).then(|| code.to_ascii_uppercase())
}

fn reader() -> Option<Arc<Reader<Vec<u8>>>> {
    let path = database();
    {
        let loaded = LOADED.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(loaded) = loaded.as_ref()
            && loaded.path == path
            && loaded.checked.elapsed() < RECHECK
        {
            return loaded.reader.clone();
        }
    }

    let mut loaded = LOADED.write().unwrap_or_else(|poisoned| poisoned.into_inner());
    let modified = std::fs::metadata(&path).and_then(|meta| meta.modified()).ok();
    let unchanged = loaded
        .as_ref()
        .is_some_and(|loaded| loaded.path == path && loaded.modified == modified);
    if !unchanged {
        let reader = modified.and_then(|_| open(&path));
        *loaded = Some(Loaded {
            path,
            modified,
            checked: Instant::now(),
            reader,
        });
    } else if let Some(loaded) = loaded.as_mut() {
        loaded.checked = Instant::now();
    }

    loaded.as_ref().and_then(|loaded| loaded.reader.clone())
}

fn open(path: &Path) -> Option<Arc<Reader<Vec<u8>>>> {
    let bytes = std::fs::read(path).ok()?;
    match checked(&bytes)
        .and_then(|_| Reader::from_source(bytes).map_err(|error| laravel::Error::msg(error.to_string())))
    {
        Ok(reader) => Some(Arc::new(reader)),
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "the country database couldn't be read");
            None
        }
    }
}

/// Whether these bytes are a country database, or why not.
fn checked(bytes: &[u8]) -> laravel::Result<()> {
    let reader = Reader::from_source(bytes).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let kind = &reader.metadata().database_type;
    if !kind.to_ascii_lowercase().contains("country") {
        return Err(laravel::Error::msg(format!("“{kind}” isn’t a country database")));
    }

    Ok(())
}

/// What `refresh` did.
#[derive(Debug, PartialEq)]
pub enum Refresh {
    Off,
    Fresh,
    Downloaded(Source),
}

/// Fetches the database when it's missing, a month old, or `force` is set.
pub async fn refresh(force: bool) -> laravel::Result<Refresh> {
    let Some(source) = source() else {
        return Ok(Refresh::Off);
    };
    let path = database();
    let age = std::fs::metadata(&path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok());
    if !force && age.is_some_and(|age| age < FRESH) {
        return Ok(Refresh::Fresh);
    }

    let bytes = match source {
        Source::DbIp => db_ip().await?,
        Source::MaxMind => maxmind().await?,
    };
    checked(&bytes)?;

    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let partial = path.with_extension("mmdb.partial");
    std::fs::write(&partial, &bytes)?;
    std::fs::rename(&partial, &path)?;
    *LOADED.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;

    Ok(Refresh::Downloaded(source))
}

/// This month's file, or last month's early in the month before the new one is out.
async fn db_ip() -> laravel::Result<Vec<u8>> {
    let now = laravel::now();
    let day: i64 = now.format("%d").to_string().parse().unwrap_or(1);
    let months = [
        now.format("%Y-%m").to_string(),
        now.minus(day.days()).format("%Y-%m").to_string(),
    ];

    for month in months {
        let response = client::get(format!(
            "https://download.db-ip.com/free/dbip-country-lite-{month}.mmdb.gz"
        ))
        .timeout(2.minutes())
        .send()
        .await?;
        if response.status().as_u16() == 404 {
            continue;
        }
        if !response.status().is_success() {
            return Err(laravel::Error::msg(format!("DB-IP answered {}", response.status())));
        }

        return unpacked(flate2::read::GzDecoder::new(&response.bytes()[..]));
    }

    Err(laravel::Error::msg(
        "DB-IP has no country database for this month or the last",
    ))
}

async fn maxmind() -> laravel::Result<Vec<u8>> {
    let config = config();
    let response = client::get("https://download.maxmind.com/geoip/databases/GeoLite2-Country/download?suffix=tar.gz")
        .basic_auth(&config.maxmind_account_id, &config.maxmind_license_key)
        .timeout(2.minutes())
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(laravel::Error::msg(format!(
            "MaxMind answered {}; check the account ID and licence key",
            response.status()
        )));
    }

    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(&response.bytes()[..]));
    for entry in archive.entries()? {
        let entry = entry?;
        if entry.path()?.extension().is_some_and(|extension| extension == "mmdb") {
            return unpacked(entry);
        }
    }

    Err(laravel::Error::msg("MaxMind’s download has no database in it"))
}

fn unpacked(reader: impl Read) -> laravel::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(MOST_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MOST_BYTES {
        return Err(laravel::Error::msg("the country database is larger than expected"));
    }

    Ok(bytes)
}
