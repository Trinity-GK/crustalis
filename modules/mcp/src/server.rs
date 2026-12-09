//! `/api/mcp`: the Model Context Protocol over HTTP (the "streamable HTTP" transport, answered with
//! plain JSON). Each request carries a bearer token, from an app someone let in (`oauth`) or a
//! personal token (`connections`), and runs the kernel's tools as that person.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::oauth;
use crate::tokens::{self, Access};
use cms_kernel::support::{audit, settings};
use cms_kernel::tools;

/// The protocol versions this server speaks, newest first.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

pub async fn handle(request: Request) -> laravel::Result<Response> {
    let access = match request.bearer_token() {
        Some(token) => tokens::authenticate(token).await?,
        None => None,
    };
    let Some(access) = access else {
        return Ok(unauthorized(&request));
    };

    let body = request.content().map(|bytes| bytes.as_ref()).unwrap_or_default();
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return Ok(Json(failure(Value::Null, -32700, "The body isn't JSON.")).with_status(400));
    };
    if message.is_array() {
        return Ok(Json(failure(Value::Null, -32600, "Send one message at a time.")).with_status(400));
    }
    // Notifications and responses need no answer.
    let Some(id) = message.get("id").cloned() else {
        return Ok(().with_status(202));
    };
    let method = message["method"].as_str().unwrap_or_default();
    let params = message.get("params").cloned().unwrap_or(Value::Null);

    audit::via(format!("AI assistant ({})", access.connection.name));
    let reply = match method {
        "initialize" => success(id, initialize(&access, &params).await?),
        "ping" => success(id, json!({})),
        "tools/list" => success(id, list(&access).await?),
        "tools/call" => success(id, call(&access, &params).await?),
        _ => failure(id, -32601, &format!("There's no method \"{method}\".")),
    };
    Ok(Json(reply).into_response())
}

/// No token, or one that doesn't work any more: says where to sign in (RFC 9728).
pub fn unauthorized(request: &Request) -> Response {
    let metadata = format!(
        "{}/.well-known/oauth-protected-resource/api/mcp",
        oauth::origin(request)
    );
    Json(json!({ "error": "invalid_token", "error_description": "Sign in to use this server." }))
        .with_status(401)
        .with_header(
            "www-authenticate",
            format!(r#"Bearer error="invalid_token", resource_metadata="{metadata}""#),
        )
}

async fn initialize(access: &Access, params: &Value) -> laravel::Result<Value> {
    let asked = params["protocolVersion"].as_str().unwrap_or_default();
    let version = VERSIONS
        .iter()
        .find(|version| **version == asked)
        .unwrap_or(&VERSIONS[0]);
    let site = settings::current().await?;
    let can_write = access.connection.can_write();

    Ok(json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "laravel-rust-cms", "title": site.site_name, "version": env!("CARGO_PKG_VERSION") },
        "instructions": format!(
            "You're working in the content management system of {site}, as {name}. Start with site_overview: it lists the content types, modules and what {name} may do. Everything you change is recorded in the audit log as done by {name} through you, and goes through the same permission checks, publishing rules and approvals as the admin panel. {mode} Write page and post bodies in Markdown.",
            site = site.site_name,
            name = access.user.name,
            mode = match can_write {
                true => "You may read and make changes; prefer drafts unless asked to publish, and trash rather than delete.",
                false => "This connection may only read.",
            },
        ),
    }))
}

async fn list(access: &Access) -> laravel::Result<Value> {
    let offered = tools::offered(&access.user, &laravel::config(), access.connection.can_write()).await?;
    Ok(json!({ "tools": offered.iter().map(|tool| tool.describe()).collect::<Vec<_>>() }))
}

async fn call(access: &Access, params: &Value) -> laravel::Result<Value> {
    let name = params["name"].as_str().unwrap_or_default();
    let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
    let outcome = tools::call(
        &access.user,
        &laravel::config(),
        access.connection.can_write(),
        name,
        arguments,
    )
    .await;

    Ok(match outcome {
        Ok(value) => json!({
            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&value)? }],
            "structuredContent": structured(value),
            "isError": false,
        }),
        Err(message) => json!({
            "content": [{ "type": "text", "text": message }],
            "isError": true,
        }),
    })
}

/// `structuredContent` must be an object.
fn structured(value: Value) -> Value {
    match value {
        Value::Object(_) => value,
        other => json!({ "result": other }),
    }
}

fn success(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn failure(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// This server doesn't open event streams or keep sessions (RFC: the client then just POSTs).
pub async fn stream() -> Response {
    ().with_status(405).with_header("allow", "POST")
}
