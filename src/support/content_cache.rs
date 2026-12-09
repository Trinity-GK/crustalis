//! Caches what the public site builds from page content: the home page list, each page's rendered
//! Markdown and language links, and the sitemap. Every key carries a content version, and any write
//! to a page or translation bumps it, so a publish shows on the very next request and stale entries
//! simply age out. Signed-in staff previewing drafts always bypass the cache.

use laravel::cache;
use laravel::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Each site's content has its own version, so one site's publish leaves the others' caches alone.
fn version_key() -> String {
    format!("content:{}:version", crate::support::sites::current_id())
}

/// How long an entry may live; a content change replaces it sooner.
const LIFETIME_HOURS: i64 = 6;

/// The cached value for `name`, or `compute`'s result, which is then cached.
pub async fn remember<T, F, Fut>(name: &str, compute: F) -> laravel::Result<T>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<T>>,
{
    let version: i64 = cache::get(&version_key()).await?.unwrap_or(0);
    let site = crate::support::sites::current_id();

    cache::remember(
        &format!("content:{site}:{version}:{name}"),
        LIFETIME_HOURS.hours(),
        compute,
    )
    .await
}

/// Marks every cached entry out of date.
pub async fn changed() -> laravel::Result<()> {
    cache::increment_or_add(&version_key(), 1, 3650.days()).await?;

    Ok(())
}
