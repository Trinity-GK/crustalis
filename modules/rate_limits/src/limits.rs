//! Where the rules apply: middleware on every web request finds the most specific rule for the
//! address and counts the visitor against it with the framework's `Throttle`, so a visitor over the
//! limit gets `429 Too Many Requests` with `Retry-After`, like the limits built into the code. Each
//! process keeps a site's rules for a few seconds rather than reading them on every request.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use cms_kernel::support::sites;

use crate::models::{RateLimit, is_protected, request_path};

/// How long a process keeps a site's rules before reading them again. A change on the screen
/// applies at once in the process that saved it, and within this long everywhere else.
pub const REFRESH: Duration = Duration::from_secs(10);

/// A site's rules and when they were read.
type Read = (Instant, Arc<Vec<RateLimit>>);

/// This application's copy of each site's rules.
#[derive(Default)]
pub struct Rules {
    sites: Mutex<HashMap<u64, Read>>,
}

/// The current site's rules.
async fn rules() -> laravel::Result<Arc<Vec<RateLimit>>> {
    let site = sites::current_id();
    let config = laravel::config();
    let Some(cache) = config.get::<Rules>() else {
        return Ok(Arc::new(RateLimit::on_site().get().await?));
    };
    if let Some((read, rules)) = cache.sites.lock().ok().and_then(|sites| sites.get(&site).cloned())
        && read.elapsed() < REFRESH
    {
        return Ok(rules);
    }

    let rules = Arc::new(RateLimit::on_site().get().await?);
    if let Ok(mut sites) = cache.sites.lock() {
        sites.insert(site, (Instant::now(), rules.clone()));
    }

    Ok(rules)
}

/// Drops this process's copy of the current site's rules, after staff change them.
pub fn forget() {
    let config = laravel::config();
    if let Some(cache) = config.get::<Rules>()
        && let Ok(mut sites) = cache.sites.lock()
    {
        sites.remove(&sites::current_id());
    }
}

/// The rule for a request, if any: the most specific one that covers it.
pub fn rule_for<'a>(rules: &'a [RateLimit], path: &str, method: &str) -> Option<&'a RateLimit> {
    rules
        .iter()
        .filter(|rule| rule.covers(path, method))
        .max_by_key(|rule| rule.specificity())
}

#[middleware]
pub async fn limit_requests(request: Request, next: Next) -> laravel::Result<Response> {
    let path = request_path(request.path()).to_owned();
    if !crate::enabled() || is_protected(&path) {
        return Ok(Box::pin(next.run(request)).await);
    }
    let rules = rules().await?;
    let Some(rule) = rule_for(&rules, &path, request.method().as_str()) else {
        return Ok(Box::pin(next.run(request)).await);
    };

    // Named after the rule and its limit: changing the limit starts everyone's count afresh, so
    // raising it lets in at once the visitors the old one held back.
    let throttle =
        Throttle::new(rule.limit()).bucket(format!("rate-limit:{}:{}/{}", rule.id, rule.max_requests, rule.per));
    // Boxed, like the requests passed on above: this wraps every request, and the rest of the stack
    // would otherwise sit on this one's.
    Box::pin(throttle.handle(request, next)).await
}
