//! `/api/mcp`: the Model Context Protocol over HTTP (the "streamable HTTP" transport, answered with
//! plain JSON). Each message carries a bearer token, from an app someone let in (`oauth`) or a
//! personal token (`connections`), and runs the kernel's tools as that person.

use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use serde_json::{Value, json};

use crate::scopes::{READ, can_write};
use cms_kernel::support::{audit, settings};
use cms_kernel::tools;
use cms_module_oauth::tokens::{self, Access};

/// The protocol versions this server speaks, newest first.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// Per connection, after the route's per-address limit: hosted assistants call from shared
/// addresses, so each person's assistant gets its own allowance.
const PER_CONNECTION: Limit = Limit::per_minute(120);

pub async fn store(request: Request) -> laravel::Result<Response> {
    let access = match request.bearer_token() {
        Some(token) => tokens::authenticate(token).await?,
        None => None,
    };
    // A token for another server (the API's apps) doesn't work here.
    let access = access.filter(|access| access.connection.holds(READ));
    let Some(access) = access else {
        return Ok(unauthorized(&request));
    };
    if let Err(limited) = rate_limit::attempt(&format!("mcp:{}", access.connection.id), PER_CONNECTION).await? {
        return Ok(Json(json!({ "error": "Too many requests. Slow down." }))
            .with_status(429)
            .with_header("retry-after", limited.retry_after().as_secs().max(1).to_string()));
    }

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
    let result = match method {
        "initialize" => initialize(&access, &params).await,
        "ping" => Ok(json!({})),
        "tools/list" => list(&access).await,
        "tools/call" => call(&access, &params).await,
        _ => return Ok(Json(failure(id, -32601, &format!("There's no method \"{method}\"."))).into_response()),
    };
    // A failure inside the CMS still answers in JSON-RPC, so the client can show it.
    let reply = match result {
        Ok(result) => success(id, result),
        Err(error) => {
            laravel::report(error);
            failure(id, -32603, "Something went wrong in the CMS; it has been reported.")
        }
    };
    Ok(Json(reply).into_response())
}

/// No token, or one that doesn't work any more: says where to sign in (RFC 9728).
pub fn unauthorized(request: &Request) -> Response {
    let metadata = format!("{}/.well-known/oauth-protected-resource/api/mcp", request.origin());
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
    let can_write = can_write(&access.connection);

    Ok(json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "crustalis", "title": site.site_name, "version": env!("CARGO_PKG_VERSION") },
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
    let offered = tools::offered(&access.user, &laravel::config(), can_write(&access.connection)).await?;
    Ok(json!({ "tools": offered.iter().map(|tool| tool.describe()).collect::<Vec<_>>() }))
}

async fn call(access: &Access, params: &Value) -> laravel::Result<Value> {
    let name = params["name"].as_str().unwrap_or_default();
    let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
    let outcome = tools::call(
        &access.user,
        &laravel::config(),
        can_write(&access.connection),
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

/// `GET`: this server doesn't open event streams, so clients just POST (as the transport allows).
pub async fn index() -> Response {
    not_offered()
}

/// `DELETE`: there are no sessions to end.
pub async fn destroy() -> Response {
    not_offered()
}

fn not_offered() -> Response {
    ().with_status(405).with_header("allow", "POST")
}
