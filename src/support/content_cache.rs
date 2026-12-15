//! Caches what the public site builds from page content: the home page list, each page's rendered
//! Markdown and language links. Every key carries a content version, and any write to a page or
//! translation bumps it, so a publish shows on the very next request and stale entries simply age
//! out. Keys carry the build too ([`builds::binary`]), so a deploy that changes what's built from the
//! same content shows at once. Signed-in staff previewing drafts always bypass the cache.

use laravel::cache;

use crate::support::builds;
use laravel::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The cache key of the current site's content version, which [`changed`] moves on. Each site's
/// content has its own version, so one site's publish leaves the others' caches alone. The response
/// cache keeps its pages per version too, so they go out of date with everything else.
pub fn version_key() -> String {
    version_key_of(crate::support::sites::current_id())
}

fn version_key_of(site: u64) -> String {
    format!("content:{site}:version")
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
        &format!("content:{site}:{version}:{}:{name}", builds::binary()),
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

/// Marks every site's cached entries out of date, for a change that isn't one site's content, such
/// as how addresses are built.
pub async fn changed_on_every_site() -> laravel::Result<()> {
    let sites: Vec<u64> = crate::models::Site::query().pluck(crate::models::Site::id).await?;
    for site in sites {
        cache::increment_or_add(&version_key_of(site), 1, 3650.days()).await?;
    }

    Ok(())
}
