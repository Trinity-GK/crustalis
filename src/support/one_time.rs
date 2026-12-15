//! Values in the shared cache that work once, such as sign-in links and codes. `cache::pull` reads
//! and then forgets in two steps, so two requests sent at the same moment could both get the value.
//! Taking one first claims it with an atomic `add`: of any number of requests, one wins.

use laravel::cache;
use laravel::prelude::*;
use serde::de::DeserializeOwned;

/// What is stored at `key`, once. `seconds` must be at least as long as the value is kept, so the
/// claim outlives it.
pub async fn take<T: DeserializeOwned>(key: &str, seconds: i64) -> laravel::Result<Option<T>> {
    if !cache::add(&format!("{key}:taken"), true, seconds.seconds()).await? {
        return Ok(None);
    }
    cache::pull(key).await
}
