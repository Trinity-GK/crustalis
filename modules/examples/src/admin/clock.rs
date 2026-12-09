//! Typed JSON requests: `useHttp` in the browser, with the response type generated from
//! `ServerClock` (`npm run types:generate`), like Nuxt's `useFetch` with typed routes.

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

/// `?name=…`. A query struct is lenient: a missing or too-long name falls back to empty.
#[laravel::query]
pub struct ClockQuery {
    #[default]
    #[validate(max_length(40))]
    name: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServerClock {
    greeting: String,
    #[ts(type = "string")]
    now: laravel::time::Timestamp,
    role: String,
}

pub async fn show(Query(query): Query<ClockQuery>) -> Json<ServerClock> {
    let name = query.name.trim();

    Json(ServerClock {
        greeting: match name.is_empty() {
            true => "Hello from Rust!".to_owned(),
            false => format!("Hello, {name}, from Rust!"),
        },
        now: laravel::now().timestamp(),
        role: laravel::config()
            .section::<cms_kernel::config::cms::Cms>()
            .app_role
            .clone(),
    })
}
