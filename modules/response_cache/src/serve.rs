//! Serving pages from the cache. Runs around Inertia's rendering (`Module::page_middleware`), after
//! the site, the locale and the visitor are known, so it stores the finished HTML or JSON.
//!
//! Only guests' `GET` requests for the routes a site chose are cached, and only when nothing about
//! the visitor shows on the page: no account, no message from the previous request, no query
//! parameter the site didn't allow. A copy is kept per site, host, language, address, Inertia
//! request, build and visitor variant (feature flags), for one version of the data: any change
//! moves every site to a new version (`changes`).

use std::path::Path;
use std::sync::OnceLock;
use std::time::UNIX_EPOCH;

use laravel::axum::body::{Body, HttpBody, to_bytes};
use laravel::axum::http::{self, HeaderValue, StatusCode, header};
use laravel::cache;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use cms_kernel::config::cms::AppRole;
use cms_kernel::support::{content_cache, i18n, sites};

use crate::changes::DATA_VERSION;
use crate::{State, rules::Rules};

/// The largest page kept, in bytes.
const LARGEST_PAGE: usize = 2 * 1024 * 1024;
/// The response header that says how the cache answered: `hit` or `miss`.
pub const HEADER: &str = "x-response-cache";

/// A cached page: its headers and body, and the script nonce the body was rendered with.
#[derive(Serialize, Deserialize)]
struct Stored {
    headers: Vec<(String, String)>,
    body: String,
    nonce: Option<String>,
}

/// Where a request's page is kept, when it may be cached.
struct Slot {
    key: String,
    counter: String,
    rules: std::sync::Arc<Rules>,
}

#[middleware]
pub async fn serve(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(state) = State::current().filter(|_| crate::enabled()) else {
        return Ok(next.run(request).await);
    };

    // Count this process's own writes first, so the page after a save is never the old one.
    flush(&state).await;

    let slot = match slot(&state, &request).await {
        Ok(slot) => slot,
        Err(error) => {
            tracing::warn!(%error, "the response cache couldn't be read; the page is served uncached");
            None
        }
    };
    let Some(slot) = slot else {
        let response = next.run(request).await;
        flush(&state).await;
        return Ok(response);
    };

    match cache::get::<Stored>(&slot.key).await {
        Ok(Some(stored)) => {
            state.stats.hit();
            return hit(stored);
        }
        Ok(None) => {}
        Err(error) => tracing::warn!(%error, "a cached page couldn't be read"),
    }

    let nonce = laravel::view::csp_nonce();
    let response = next.run(request).await;
    flush(&state).await;
    state.stats.miss();

    keep(&state, &slot, response, nonce).await
}

async fn flush(state: &State) {
    if let Err(error) = state.changes.flush().await {
        tracing::warn!(%error, "the response cache couldn't count a change; it will try again");
    }
}

/// Where the request's page is kept, or `None` when it isn't cached.
async fn slot(state: &State, request: &Request) -> laravel::Result<Option<Slot>> {
    if request.method().as_str() != "GET" || AppRole::current().is_admin_path(request.path()) {
        return Ok(None);
    }
    let Some(route) = request.current_route().map(|route| route.uri().to_owned()) else {
        return Ok(None);
    };
    let query = request.uri().query().unwrap_or_default();
    if request.path().len() > 512 || personal(request).await? {
        return Ok(None);
    }

    let site = sites::current_id();
    let versions: Vec<Option<i64>> = cache::many([DATA_VERSION.to_owned(), content_cache::version_key()]).await?;
    let (data, content) = (versions[0].unwrap_or(0), versions[1].unwrap_or(0));

    let rules = state.rules(site, (data, content)).await?;
    if !rules.caches(&route) || !rules.allows_query(query) {
        return Ok(None);
    }

    let Some(inertia) = inertia_headers(request) else {
        return Ok(None);
    };
    let variant = cms_kernel::modules::page_variant().await?;

    // The scheme, host and port as the trusted proxies say: a page may build links from them, so a
    // forged `Host` header gets a copy of its own rather than a say in everyone's.
    let origin = request.origin();
    let mut hash = Sha256::new();
    for part in [
        origin.as_str(),
        i18n::current().as_str(),
        request.path(),
        query,
        &inertia,
        &build(),
        variant.as_deref().unwrap_or_default(),
    ] {
        hash.update(part.as_bytes());
        // Parts are separated by a byte none of them contains, so no two requests share a key.
        hash.update([0]);
    }
    let prefix = format!("response_cache:{site}:{data}:{content}");

    Ok(Some(Slot {
        key: format!("{prefix}:{}", hex::encode(hash.finalize())),
        counter: format!("{prefix}:pages"),
        rules,
    }))
}

/// What one request leaves in the session for the next page to show: validation errors, old input,
/// messages and Inertia's flash data.
const LEFT_FOR_THE_NEXT_PAGE: [&str; 6] = [
    "errors",
    "inertia.errors",
    "inertia.flash_data",
    "_old_input",
    "status",
    "notice",
];

/// Whether the page may show something of this visitor's: they're signed in, or the previous
/// request left them a message or validation errors.
async fn personal(request: &Request) -> laravel::Result<bool> {
    let user: Option<cms_kernel::models::User> = request.user().await?;
    if user.is_some() {
        return Ok(true);
    }
    let Ok(session) = request.session() else {
        return Ok(false);
    };
    let flashed = ["_flash.old", "_flash.new"]
        .iter()
        .any(|key| session.get::<Vec<String>>(key).is_some_and(|keys| !keys.is_empty()));

    Ok(flashed || LEFT_FOR_THE_NEXT_PAGE.iter().any(|key| session.has(key)))
}

/// The request's Inertia headers, which change what's sent (a page's JSON instead of HTML, the
/// props of a partial reload), as one string; `None` when they're too long to be ordinary.
fn inertia_headers(request: &Request) -> Option<String> {
    let mut headers: Vec<String> = request
        .headers()
        .iter()
        .filter(|(name, _)| name.as_str().starts_with("x-inertia") || name.as_str() == "precognition")
        .map(|(name, value)| format!("{name}:{}", String::from_utf8_lossy(value.as_bytes())))
        .collect();
    headers.sort();
    let headers = headers.join("\n");

    (headers.len() <= 1024).then_some(headers)
}

/// The build: the binary, and the frontend assets it serves (which can be rebuilt while it runs).
/// A deploy changes it, so no page from the last build is served.
fn build() -> String {
    static BINARY: OnceLock<String> = OnceLock::new();
    let binary = BINARY.get_or_init(|| std::env::current_exe().map_or_else(|_| "-".to_owned(), |path| stamp(&path)));
    let config = laravel::config();

    format!(
        "{binary};{};{}",
        stamp(&config.app.public_path("build/manifest.json")),
        stamp(&config.app.base_path.join("bootstrap/ssr/ssr.js"))
    )
}

fn stamp(path: &Path) -> String {
    let Ok(metadata) = std::fs::metadata(path) else {
        return "-".to_owned();
    };
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_nanos());

    format!("{}:{modified}", metadata.len())
}

/// The cached page as a response, with this request's script nonce in place of the stored one.
fn hit(stored: Stored) -> laravel::Result<Response> {
    let body = match (&stored.nonce, laravel::view::csp_nonce()) {
        (Some(old), Some(new)) if !old.is_empty() => stored.body.replace(old.as_str(), &new),
        _ => stored.body,
    };

    let mut response = http::Response::builder().status(StatusCode::OK);
    for (name, value) in &stored.headers {
        response = response.header(name.as_str(), value.as_str());
    }
    let response = response
        .header(HEADER, "hit")
        .body(Body::from(body))
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(Response::from_http(response))
}

/// Keeps the page when it's the same for every guest, and sends it on.
async fn keep(state: &State, slot: &Slot, response: Response, nonce: Option<String>) -> laravel::Result<Response> {
    if !cacheable(&response) {
        return Ok(response);
    }

    let (mut parts, body) = response.into_http().into_parts();
    let bytes = match to_bytes(body, LARGEST_PAGE + 1).await {
        Ok(bytes) => bytes,
        Err(error) => return Err(laravel::Error::msg(error.to_string())),
    };
    parts.headers.insert(HEADER, HeaderValue::from_static("miss"));

    // Every header is kept as it was sent, or the page isn't kept: a copy must be the same page.
    let headers: Option<Vec<(String, String)>> = parts
        .headers
        .iter()
        .filter(|(name, _)| ![header::CONTENT_LENGTH, header::DATE].contains(name) && name.as_str() != HEADER)
        .map(|(name, value)| Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned())))
        .collect();
    if let (Some(headers), Ok(text)) = (headers, std::str::from_utf8(&bytes))
        && bytes.len() <= LARGEST_PAGE
    {
        let stored = Stored {
            headers,
            body: text.to_owned(),
            nonce,
        };
        match store(slot, &stored).await {
            Ok(true) => state.stats.stored(),
            Ok(false) => {}
            Err(error) => tracing::warn!(%error, "a page couldn't be cached"),
        }
    }

    Ok(Response::from_http(http::Response::from_parts(
        parts,
        Body::from(bytes),
    )))
}

/// Whether a response is the same for every guest: a complete page with no cookie, which the
/// handler didn't mark private, whose body is in memory.
fn cacheable(response: &Response) -> bool {
    let headers = response.headers();
    let private = headers
        .get_all(header::CACHE_CONTROL)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .any(|value| {
            let value = value.to_ascii_lowercase();
            value.contains("private") || value.contains("no-store")
        });
    let in_memory = HttpBody::size_hint(response.body())
        .exact()
        .is_some_and(|length| length <= LARGEST_PAGE as u64);

    response.status() == StatusCode::OK
        && !private
        && in_memory
        && !headers.contains_key(header::SET_COOKIE)
        && headers.contains_key(header::CONTENT_TYPE)
}

/// Keeps the page, unless this version of the data has as many as the site allows. Returns whether
/// it was kept.
async fn store(slot: &Slot, stored: &Stored) -> laravel::Result<bool> {
    let lifetime = slot.rules.lifetime.minutes();
    let pages = cache::increment_or_add(&slot.counter, 1, lifetime).await?;
    if pages > slot.rules.max_pages {
        return Ok(false);
    }
    cache::put(&slot.key, stored, lifetime).await?;

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(status: u16, headers: &[(&str, &str)], body: Body) -> Response {
        let mut response = http::Response::builder().status(status);
        for (name, value) in headers {
            response = response.header(*name, *value);
        }
        Response::from_http(response.body(body).unwrap())
    }

    const HTML: (&str, &str) = ("content-type", "text/html");

    #[test]
    fn only_a_complete_page_for_everyone_is_kept() {
        assert!(cacheable(&response(200, &[HTML], Body::from("<p>Hi</p>"))));
        assert!(cacheable(&response(
            200,
            &[HTML, ("cache-control", "public, max-age=60")],
            Body::from("x")
        )));

        assert!(!cacheable(&response(404, &[HTML], Body::from("x"))));
        assert!(!cacheable(&response(302, &[HTML], Body::from("x"))));
        assert!(!cacheable(&response(200, &[], Body::from("x"))));
        assert!(!cacheable(&response(
            200,
            &[HTML, ("set-cookie", "a=b")],
            Body::from("x")
        )));
        assert!(!cacheable(&response(
            200,
            &[HTML, ("cache-control", "private")],
            Body::from("x")
        )));
        assert!(!cacheable(&response(
            200,
            &[HTML, ("Cache-Control", "No-Store")],
            Body::from("x")
        )));
        assert!(!cacheable(&response(
            200,
            &[HTML],
            Body::from("x".repeat(LARGEST_PAGE + 1))
        )));

        // A stream's length isn't known: it may never end.
        let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes_of("x"))]);
        assert!(!cacheable(&response(200, &[HTML], Body::from_stream(stream))));
    }

    fn bytes_of(text: &str) -> laravel::axum::body::Bytes {
        laravel::axum::body::Bytes::copy_from_slice(text.as_bytes())
    }
}
