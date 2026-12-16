//! What visitors' browsers report with `navigator.sendBeacon`: the pages they open and what they
//! click, in batches. Beacons come without a CSRF token and answer 204 whether or not anything was
//! kept, so a page learns nothing from them.
//!
//! Nothing here identifies anyone, so the site needs no consent banner for it: no cookie or other
//! storage on the device, no address or browser string kept, and no account. The visitor is a hash
//! of the address, browser and site under a salt that's random per day and only ever in the cache
//! (`fingerprint::visitor`), hashed again for this module, so a visitor's events link up for one
//! day and can't be linked to the next day's, or to another module's tables. Signed-in people,
//! staff, bots and browsers that send Global Privacy Control or Do Not Track aren't recorded.

use laravel::auth::Auth;
use laravel::prelude::*;
use serde::Deserialize;

use cms_kernel::models::User;
use cms_kernel::support::bots::is_bot;
use cms_kernel::support::{fingerprint, request_info, sites};

use crate::models::{CLICK, ClickEvent, Recorded, VIEW};

/// The largest beacon body read.
pub const MOST_BYTES: usize = 32 * 1024;
/// Events kept from one beacon.
pub const MOST_EVENTS: usize = 50;
/// The oldest an event in a beacon may be, in milliseconds; older ones are dropped.
const OLDEST_MS: u64 = 10 * 60 * 1000;

#[derive(Deserialize)]
struct Beacon {
    events: Vec<Reported>,
}

#[derive(Deserialize)]
struct Reported {
    kind: String,
    path: String,
    #[serde(default)]
    element: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    target: Option<String>,
    /// How long before the beacon was sent it happened, in milliseconds.
    #[serde(default)]
    ago: u64,
}

pub async fn store(auth: Auth<User>, request: Request) -> laravel::Result<StatusCode> {
    let body = request.content().map(|bytes| bytes.to_vec()).unwrap_or_default();
    let Ok(beacon) = serde_json::from_slice::<Beacon>(&body[..body.len().min(MOST_BYTES)]) else {
        return Ok(StatusCode::NO_CONTENT);
    };
    if !recorded(&auth, &request).await? {
        return Ok(StatusCode::NO_CONTENT);
    }

    let now = laravel::now();
    let events: Vec<Recorded> = beacon
        .events
        .into_iter()
        .take(MOST_EVENTS)
        .filter(|event| event.ago <= OLDEST_MS)
        .filter_map(|event| {
            let at = now
                .minus(i64::try_from(event.ago).unwrap_or_default().milliseconds())
                .timestamp();
            reduce(event, at)
        })
        .collect();

    let host = request.header("host").unwrap_or_default().to_ascii_lowercase();
    let visitor = fingerprint::sha256(format!("clicks:{}", fingerprint::visitor(&request).await?));
    ClickEvent::record(
        sites::for_host(&host).await?,
        &now.format("%Y-%m-%d").to_string(),
        &visitor[..16],
        &events,
    )
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Whether this browser's events are kept: the module records, and the visitor is an anonymous
/// person who hasn't asked not to be tracked.
async fn recorded(auth: &Auth<User>, request: &Request) -> laravel::Result<bool> {
    let opted_out = ["sec-gpc", "dnt"]
        .iter()
        .any(|header| request.header(*header).is_some_and(|value| value.trim() == "1"));
    if opted_out || is_bot(request.header("user-agent").unwrap_or_default()) {
        return Ok(false);
    }
    if auth.user().await?.is_some() {
        return Ok(false);
    }

    crate::recording().await
}

fn reduce(event: Reported, at: laravel::time::Timestamp) -> Option<Recorded> {
    let kind = match event.kind.as_str() {
        "view" => VIEW,
        "click" => CLICK,
        _ => return None,
    };
    let path = page_path(&event.path)?;
    if kind == VIEW {
        return Some(Recorded {
            kind,
            path,
            element: None,
            label: None,
            target: None,
            at,
        });
    }

    Some(Recorded {
        kind,
        path,
        element: event.element.as_deref().and_then(element),
        label: event.label.as_deref().and_then(label),
        target: event.target.as_deref().and_then(target),
        at,
    })
}

/// A path on the site without its query or fragment, or `None` for one that's never kept: account
/// screens, machinery and secret links.
pub fn page_path(path: &str) -> Option<String> {
    const SKIPPED: [&str; 14] = [
        "/settings",
        "/login",
        "/logout",
        "/register",
        "/forgot-password",
        "/reset-password",
        "/verify-email",
        "/confirm-password",
        "/two-factor",
        "/magic-link",
        "/passkeys",
        "/auth/",
        "/preview/",
        "/newsletter/",
    ];

    let path = path.split(['?', '#']).next().unwrap_or_default();
    let skipped = SKIPPED.iter().any(|skipped| path.starts_with(skipped));
    if !path.starts_with('/') || path.starts_with("//") || skipped || request_info::has_token(path) {
        return None;
    }

    Some(path.chars().take(255).collect())
}

/// What was clicked, as the script describes it: tag names, ids and `›`, nothing else.
pub fn element(element: &str) -> Option<String> {
    let kept: String = element
        .chars()
        .filter(|char| char.is_ascii_alphanumeric() || matches!(char, ' ' | '›' | '#' | '-' | '_' | '[' | ']' | '='))
        .take(100)
        .collect();

    Some(kept.trim().to_owned()).filter(|kept| !kept.is_empty())
}

/// A link's or button's words, on one line and short. Words that look like an email address or a
/// long number (a phone number, an order) are left out, in case a page shows someone's own.
pub fn label(label: &str) -> Option<String> {
    let personal = |word: &&str| word.contains('@') || word.chars().filter(char::is_ascii_digit).count() >= 6;
    let words: Vec<&str> = label.split_whitespace().filter(|word| !personal(word)).collect();
    let line: String = words
        .join(" ")
        .chars()
        .filter(|char| !char.is_control())
        .take(80)
        .collect();

    Some(line).filter(|line| !line.is_empty())
}

/// Where a link goes: a path here without its query, or only the host of another site.
pub fn target(target: &str) -> Option<String> {
    if target.starts_with('/') && !target.starts_with("//") {
        let path = target.split(['?', '#']).next().unwrap_or_default();
        return (!request_info::has_token(path)).then(|| path.chars().take(255).collect());
    }

    let (scheme, rest) = target.trim().split_once("://")?;
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?.to_ascii_lowercase();

    Some(host.chars().take(255).collect()).filter(|host: &String| !host.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_path() {
        assert_eq!(page_path("/pricing?plan=pro#faq").as_deref(), Some("/pricing"));
        assert_eq!(page_path("/settings/profile"), None);
        assert_eq!(page_path("https://example.com/"), None);
        assert_eq!(page_path("//example.com/"), None);
    }

    #[test]
    fn leaves_out_what_could_be_personal_in_a_label() {
        assert_eq!(label("  Email   anna@example.com now ").as_deref(), Some("Email now"));
        assert_eq!(label("Call +49 1701234567").as_deref(), Some("Call +49"));
        assert_eq!(label("Order 12345678"), Some("Order".to_owned()));
        assert_eq!(label("   "), None);
        assert_eq!(label(&"a".repeat(300)).map(|label| label.len()), Some(80));
    }

    #[test]
    fn keeps_only_another_sites_host() {
        assert_eq!(
            target("https://user:pw@Shop.Example.com/cart?id=9").as_deref(),
            Some("shop.example.com")
        );
        assert_eq!(target("/pricing?ref=x").as_deref(), Some("/pricing"));
        assert_eq!(target("mailto:anna@example.com"), None);
        assert_eq!(target("javascript:alert(1)"), None);
    }

    #[test]
    fn keeps_only_tags_ids_and_separators_of_an_element() {
        assert_eq!(element("nav › a#home").as_deref(), Some("nav › a#home"));
        assert_eq!(element("main › button<script>").as_deref(), Some("main › buttonscript"));
    }
}
