//! Errors from the API as problem details (RFC 9457): `application/problem+json` with `type`,
//! `title`, `status` and `detail`, plus `errors` for invalid input in the admin forms' shape.
//! Wraps the API's routes, so it sees the JSON error Laravel
//! rendered and rewrites it; successful answers pass through untouched.

use laravel::axum::body::{Body, to_bytes};
use laravel::axum::http::{self, HeaderValue, header};
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::{Value, json};

/// The largest error body rewritten; larger ones (none are) pass as they are.
const LARGEST: usize = 256 * 1024;

pub const CONTENT_TYPE: &str = "application/problem+json";

#[middleware]
pub async fn problem_details(request: Request, next: Next) -> laravel::Result<Response> {
    // Tells an app where to sign in (RFC 9728 §5.1).
    let challenge = format!(
        "Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource{}\"",
        request.origin(),
        crate::apps::RESOURCE
    );
    let response = next.run(request).await;
    let status = response.status();
    let json = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"));
    if status.as_u16() < 400 || !json {
        return Ok(response);
    }

    let (mut parts, body) = response.into_http().into_parts();
    let bytes = to_bytes(body, LARGEST)
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    let rendered: Value = serde_json::from_slice(&bytes).unwrap_or_default();

    let title = status.canonical_reason().unwrap_or("Error");
    let mut problem = json!({ "type": "about:blank", "title": title, "status": status.as_u16() });
    if let Some(message) = rendered["message"].as_str().filter(|message| *message != title) {
        problem["detail"] = json!(message);
    }
    if let Some(errors) = rendered.get("errors") {
        problem["errors"] = errors.clone();
    }

    parts
        .headers
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(CONTENT_TYPE));
    parts.headers.remove(header::CONTENT_LENGTH);
    if status == http::StatusCode::UNAUTHORIZED {
        let challenge = HeaderValue::from_str(&challenge).unwrap_or(HeaderValue::from_static("Bearer"));
        parts.headers.insert(header::WWW_AUTHENTICATE, challenge);
    }

    Ok(Response::from_http(http::Response::from_parts(
        parts,
        Body::from(serde_json::to_vec(&problem)?),
    )))
}
