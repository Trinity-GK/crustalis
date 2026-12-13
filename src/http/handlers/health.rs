//! `/health`: a detailed readiness check for monitoring (database, cache, queue, storage). `/up`
//! stays the cheap liveness probe: public, no checks, nothing but "up". `/health` answers callers
//! with `HEALTH_TOKEN` as a bearer token, or from an address in `HEALTH_ALLOWED_IPS` (IPs or CIDR
//! ranges, for monitors that can't send headers); with neither set it isn't served at all, since
//! the details are for operators only. Its body never carries error messages, hosts or versions:
//! a failed check is reported (logs, error tracker) and shows only as `down`.

use laravel::cache;
use laravel::config::Section;
use laravel::db;
use laravel::prelude::*;
use laravel::storage;
use serde_json::{Value, json};

use crate::config::cms::Cms;
use crate::support::queue_info;
use std::net::IpAddr;
use std::time::Instant;

#[derive(Debug, Clone, Section)]
pub struct HealthConfig {
    #[env("HEALTH_TOKEN")]
    pub token: Option<String>,

    /// Comma-separated IPs or CIDR ranges allowed without the token, like `203.0.113.7,10.0.0.0/8`.
    #[env("HEALTH_ALLOWED_IPS", default = "")]
    pub allowed_ips: String,

    /// Failed jobs above this count mark the queue as degraded.
    #[env("HEALTH_MAX_FAILED_JOBS", default = 10)]
    pub max_failed_jobs: u64,
}

pub async fn show(config: Section<HealthConfig>, request: Request) -> laravel::Result<Response> {
    authorize(&config, &request)?;

    let database = check(async { db::table("migrations").count().await.map(|_| json!({})) }).await;

    let queue = check(async {
        let pending = queue_info::pending().await?;
        let failed = queue_info::failed().await?;
        let status = if failed > config.max_failed_jobs {
            "degraded"
        } else {
            "ok"
        };

        Ok(json!({ "status": status, "pending": pending, "failed": failed }))
    })
    .await;

    // Rate limits, scheduler locks and the page cache live in the cache, so every instance must reach it.
    let cache = check(async {
        let key = format!("health-check:{}", laravel::str::random(8));
        cache::put(&key, "ok", 10.seconds()).await?;
        let read: Option<String> = cache::pull(&key).await?;
        if read.as_deref() != Some("ok") {
            return Err(laravel::Error::msg("the cache didn't return what was stored"));
        }

        Ok(json!({ "store": laravel::config().section::<laravel::config::cache::Cache>().default }))
    })
    .await;

    // Uploads go to the media disk, which all instances share...
    let storage = check(async {
        let name = laravel::config().section::<Cms>().media_disk.clone();
        let disk = storage::disk(&name)?;
        let path = format!(".health-check-{}", laravel::str::random(8));
        disk.put(&path, "ok").await?;
        disk.delete(&path).await?;

        Ok(json!({ "disk": name }))
    })
    .await;

    let statuses =
        [&database, &cache, &queue, &storage].map(|check| check["status"].as_str().unwrap_or("down").to_owned());
    let overall = if statuses.iter().any(|status| status == "down") {
        "down"
    } else if statuses.iter().any(|status| status == "degraded") {
        "degraded"
    } else {
        "ok"
    };

    let body = json!({
        "status": overall,
        "checks": { "database": database, "cache": cache, "queue": queue, "storage": storage },
    });

    let code = if overall == "down" {
        StatusCode::SERVICE_UNAVAILABLE
    } else {
        StatusCode::OK
    };

    Ok(Json(body)
        .into_response()
        .with_status(code)
        .with_header("cache-control", "no-store"))
}

/// Lets the request through when it carries `HEALTH_TOKEN` or comes from `HEALTH_ALLOWED_IPS`;
/// with neither set, answers 404 as if there were nothing here. Modules with operator endpoints
/// (the insights module's `/metrics`) use the same rule.
pub fn authorize(config: &HealthConfig, request: &Request) -> laravel::Result<()> {
    let token = config.token.as_deref().filter(|token| !token.is_empty());
    let allowed: Vec<&str> = config
        .allowed_ips
        .split(',')
        .map(str::trim)
        .filter(|range| !range.is_empty())
        .collect();
    if token.is_none() && allowed.is_empty() {
        laravel::abort!(404);
    }

    let by_token = token.is_some_and(|expected| {
        request
            .bearer_token()
            .is_some_and(|given| constant_time_eq::constant_time_eq(given.as_bytes(), expected.as_bytes()))
    });
    let ip = request.ip();
    let by_address = allowed.iter().any(|range| in_range(ip, range));
    laravel::abort_unless(by_token || by_address, 401)?;

    Ok(())
}

async fn check(probe: impl Future<Output = laravel::Result<Value>>) -> Value {
    let started = Instant::now();

    match probe.await {
        Ok(mut details) => {
            if details.get("status").is_none() {
                details["status"] = json!("ok");
            }
            details["ms"] = json!(started.elapsed().as_millis());
            details
        }
        Err(error) => {
            laravel::report(error);
            json!({ "status": "down", "ms": started.elapsed().as_millis() })
        }
    }
}

/// Whether `ip` is `range`: one address, or a CIDR block like `10.0.0.0/8`.
pub fn in_range(ip: IpAddr, range: &str) -> bool {
    let (address, bits) = match range.split_once('/') {
        Some((address, bits)) => (address, bits.parse::<u32>().ok()),
        None => (range, None),
    };
    let Ok(network) = address.parse::<IpAddr>() else {
        return false;
    };
    // An IPv4 client may arrive as an IPv6-mapped address.
    let ip = match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(ip),
        v4 => v4,
    };

    match (ip, network) {
        (IpAddr::V4(ip), IpAddr::V4(network)) => {
            let bits = bits.unwrap_or(32).min(32);
            let mask = u32::MAX.checked_shl(32 - bits).unwrap_or(0);
            u32::from(ip) & mask == u32::from(network) & mask
        }
        (IpAddr::V6(ip), IpAddr::V6(network)) => {
            let bits = bits.unwrap_or(128).min(128);
            let mask = u128::MAX.checked_shl(128 - bits).unwrap_or(0);
            u128::from(ip) & mask == u128::from(network) & mask
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::in_range;

    #[test]
    fn addresses_match_single_ips_and_cidr_ranges() {
        let ip = |text: &str| text.parse().unwrap();

        assert!(in_range(ip("203.0.113.7"), "203.0.113.7"));
        assert!(!in_range(ip("203.0.113.8"), "203.0.113.7"));
        assert!(in_range(ip("10.1.2.3"), "10.0.0.0/8"));
        assert!(!in_range(ip("11.1.2.3"), "10.0.0.0/8"));
        assert!(in_range(ip("::ffff:10.1.2.3"), "10.0.0.0/8"));
        assert!(in_range(ip("2001:db8::1"), "2001:db8::/32"));
        assert!(!in_range(ip("2001:db9::1"), "2001:db8::/32"));
        assert!(in_range(ip("1.2.3.4"), "0.0.0.0/0"));
        assert!(!in_range(ip("1.2.3.4"), "not an address"));
    }
}
