//! RFC 8414: how an app signs people in here.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::flow::origin;
use crate::hooks::servers;

pub async fn show(request: Request) -> Json<Value> {
    let base = origin(&request);
    let scopes: Vec<&str> = servers()
        .iter()
        .flat_map(|server| server.oauth_scopes().iter().copied())
        .collect();
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/oauth/authorize"),
        "token_endpoint": format!("{base}/api/oauth/token"),
        "registration_endpoint": format!("{base}/api/oauth/register"),
        "revocation_endpoint": format!("{base}/api/oauth/revoke"),
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "revocation_endpoint_auth_methods_supported": ["none"],
        "scopes_supported": scopes,
    }))
}
