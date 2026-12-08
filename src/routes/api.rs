use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::config::cms::AppRole;
use crate::http::guards::ApiTokens;
use crate::http::handlers::{api, api_docs};

/// The API is part of the public site service: `Authorization: Bearer cms_…` with a personal access
/// token, throttled per token owner. Requests are first throttled per address, so ones with bad
/// tokens (each costing a hash and a lookup) are limited too.
pub fn routes(route: &mut Router, role: AppRole) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    if role.serves_site() {
        route.get("/openapi.json", api_docs::index);

        route
            .middleware((
                Throttle::per_minute(120).bucket("api-address"),
                Authenticate::via::<ApiTokens>(),
                Throttle::per_minute(60).bucket("api"),
            ))
            .group(|route| {
                route.get("/me", api::me);
                route.get("/pages", api::pages);
            });
    }

    route.fallback(async || laravel::abort(404));
}
