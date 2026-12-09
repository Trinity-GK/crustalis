use laravel::prelude::*;
use serde_json::json;

use crate::config::cms::AppRole;
use crate::modules::Module;

/// `/api/…`: the framework version, and what switched-on modules add (`Module::api_routes`), such
/// as the api module's token-authenticated content endpoints.
pub fn routes(route: &mut Router, role: AppRole, modules: &[&'static dyn Module]) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    for module in modules {
        module.api_routes(route, role);
    }

    route.fallback(async || laravel::abort(404));
}
