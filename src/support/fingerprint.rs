use laravel::cache;
use laravel::http::Request;
use laravel::prelude::*;
use sha2::{Digest, Sha256};

/// A hex SHA-256 digest, for storing or comparing secrets without keeping them (API tokens, session
/// IDs shown to the browser, password-hash fingerprints in a pending 2FA challenge).
pub fn sha256(value: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(value.as_ref()))
}

/// Today's hash of the visitor making `request`: their address, browser and the site's host, with
/// a salt that's random per day and kept only in the cache for two days. The same visitor gets the
/// same hash all day, and a new one tomorrow that nobody (us included) can link to today's, so it
/// counts one vote a day without a cookie or anything personal kept.
pub async fn visitor(request: &Request) -> laravel::Result<String> {
    let agent = request.header("user-agent").unwrap_or_default();
    let host = request.header("host").unwrap_or_default().to_ascii_lowercase();
    visitor_on(&today(), &request.ip().to_string(), agent, &host).await
}

pub async fn visitor_on(day: &str, ip: &str, agent: &str, host: &str) -> laravel::Result<String> {
    let digest = Sha256::new()
        .chain_update(salt(day).await?)
        .chain_update([0])
        .chain_update(host)
        .chain_update([0])
        .chain_update(ip)
        .chain_update([0])
        .chain_update(agent)
        .finalize();
    Ok(hex::encode(&digest[..16]))
}

fn today() -> String {
    laravel::now().format("%Y-%m-%d").to_string()
}

/// The day's salt, made by whichever request needs it first.
async fn salt(day: &str) -> laravel::Result<String> {
    let key = format!("fingerprint:salt:{day}");
    if let Some(salt) = cache::get::<String>(&key).await? {
        return Ok(salt);
    }
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| laravel::Error::msg(error.to_string()))?;
    cache::add(&key, hex::encode(bytes), 2.days()).await?;
    Ok(cache::get::<String>(&key).await?.unwrap_or_else(|| hex::encode(bytes)))
}
