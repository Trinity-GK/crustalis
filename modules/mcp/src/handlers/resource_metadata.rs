//! RFC 9728: where the MCP server's tokens come from.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::scopes::SCOPES;

pub async fn show(request: Request) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({
        "resource": format!("{}/api/mcp", request.origin()),
        "authorization_servers": [request.origin()],
        "scopes_supported": SCOPES,
        "bearer_methods_supported": ["header"],
        "resource_name": cms_kernel::support::settings::current().await?.site_name,
    })))
}
