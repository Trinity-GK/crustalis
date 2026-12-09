//! RFC 9728: where the MCP server's tokens come from.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::oauth::{origin, resource};
use crate::tokens::SCOPES;

pub async fn show(request: Request) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({
        "resource": resource(&request),
        "authorization_servers": [origin(&request)],
        "scopes_supported": SCOPES,
        "bearer_methods_supported": ["header"],
        "resource_name": cms_kernel::support::settings::current().await?.site_name,
    })))
}
