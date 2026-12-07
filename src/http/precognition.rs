//! Server side of [Laravel Precognition](https://laravel.com/docs/precognition) for Laravel for Rust.
//!
//! A Precognition request (`Precognition: true`) asks a route to run its validation and
//! authorization without running the handler, so the frontend can show live errors that come
//! from the same Rust rules that guard the real submit. Two pieces make that work:
//!
//! - [`Form<T>`]: a drop-in for `Valid<T>`. It validates and authorizes exactly like `Valid<T>`; on a
//!   Precognition request that passes, it answers `204` before the handler body can run.
//! - [`precognitive`]: route middleware that marks responses as Precognition responses and trims
//!   `422` errors to the fields named in `Precognition-Validate-Only`.
//!
//! Attach `precognitive` only to routes whose handler takes `Form<T>`. A handler that takes plain
//! `Valid<T>` has no early exit, so it would save the data on a Precognition request.

use std::ops::{Deref, DerefMut};

use laravel::axum::body::{Body, to_bytes};
use laravel::axum::extract::FromRequest;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

const MAX_ERROR_BODY: usize = 1024 * 1024;

/// Validated input, like `Valid<T>`, that stops after validation on Precognition requests.
pub struct Form<T>(pub T);

impl<S, T> FromRequest<S> for Form<T>
where
    S: Send + Sync,
    T: DeserializeOwned + ValidatesRequest + Send,
{
    type Rejection = Response;

    async fn from_request(request: laravel::axum::extract::Request, state: &S) -> Result<Self, Self::Rejection> {
        let is_precognition = is_precognitive_header(request.headers().get("precognition"));

        let request = Request::from_request(request, state)
            .await
            .map_err(IntoResponse::into_response)?;

        let input: T = request
            .validate()
            .await
            .map_err(|error| laravel::Error::from(error).into_response())?;

        if is_precognition {
            return Err(success());
        }

        Ok(Self(input))
    }
}

impl<T> Deref for Form<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for Form<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

#[middleware]
pub async fn precognitive(request: Request, next: Next) -> laravel::Result<Response> {
    if !is_precognitive(&request) {
        return Ok(vary(next.run(request).await));
    }

    let only = request.header("precognition-validate-only").map(str::to_owned);

    let response = next.run(request).await;

    let response = match (response.status(), only) {
        (StatusCode::UNPROCESSABLE_ENTITY, Some(only)) => only_errors_for(response, &only).await?,
        _ => response,
    };

    Ok(vary(response.with_header("precognition", "true")))
}

/// Whether the request is a Precognition check, so middleware and handlers with side effects
/// (audit entries, counters, emails) can skip them.
pub fn is_precognitive(request: &Request) -> bool {
    is_precognitive_header(request.header("precognition"))
}

/// A Precognition "nothing to report" answer, without running the handler.
pub fn success() -> Response {
    vary(
        StatusCode::NO_CONTENT
            .into_response()
            .with_header("precognition", "true")
            .with_header("precognition-success", "true"),
    )
}

fn is_precognitive_header<V: AsRef<[u8]>>(value: Option<V>) -> bool {
    value.is_some_and(|value| value.as_ref() == b"true")
}

/// Appends `Precognition` to `Vary` rather than replacing what other middleware set.
fn vary(response: Response) -> Response {
    let mut response = response.into_http();
    response
        .headers_mut()
        .append("vary", laravel::axum::http::HeaderValue::from_static("Precognition"));

    Response::from_http(response)
}

/// Keeps only the errors for the fields named in `Precognition-Validate-Only`. When none remain,
/// the fields the user touched are valid, so the response becomes a Precognition success...
async fn only_errors_for(response: Response, only: &str) -> laravel::Result<Response> {
    let (mut parts, body) = response.into_http().into_parts();
    let bytes = to_bytes(body, MAX_ERROR_BODY)
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    let Ok(mut json) = serde_json::from_slice::<Value>(&bytes) else {
        return Ok(Response::from_http(http_response(parts, Body::from(bytes))));
    };

    let Some(errors) = json.get_mut("errors").and_then(Value::as_object_mut) else {
        return Ok(Response::from_http(http_response(parts, Body::from(bytes))));
    };

    let kept: Map<String, Value> = errors
        .iter()
        .filter(|(key, _)| validate_only_contains(only, key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();

    if kept.is_empty() {
        return Ok(success());
    }

    let first = kept
        .values()
        .next()
        .and_then(|messages| messages.get(0))
        .and_then(Value::as_str)
        .unwrap_or("The given data was invalid.")
        .to_owned();

    *errors = kept;
    json["message"] = Value::String(first);
    parts.headers.remove("content-length");

    Ok(Response::from_http(http_response(parts, Body::from(json.to_string()))))
}

fn http_response(parts: laravel::axum::http::response::Parts, body: Body) -> laravel::axum::http::Response<Body> {
    laravel::axum::http::Response::from_parts(parts, body)
}

// Field matching below follows laravel/rust-framework#834 (MIT): comma-separated, untrimmed
// patterns where `*` stands for one or more characters within a single dot-separated segment.
// Matching is linear in pattern × segment length, since the header comes from the client.

/// Whether the `Precognition-Validate-Only` header names `field`, such as `items.0.qty` for `items.*.qty`.
fn validate_only_contains(header: &str, field: &str) -> bool {
    header
        .as_bytes()
        .split(|&byte| byte == b',')
        .any(|pattern| matches(pattern, field.as_bytes()))
}

fn matches(pattern: &[u8], field: &[u8]) -> bool {
    let mut patterns = pattern.split(|&byte| byte == b'.');
    let mut segments = field.split(|&byte| byte == b'.');

    loop {
        match (patterns.next(), segments.next()) {
            (Some(pattern), Some(segment)) if segment_matches(pattern, segment) => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}

fn segment_matches(pattern: &[u8], segment: &[u8]) -> bool {
    let (mut p, mut s) = (0, 0);
    let mut star = None;

    while s < segment.len() {
        if pattern.get(p) == Some(&b'*') {
            star = Some((p + 1, s + 1));
            p += 1;
            s += 1;
        } else if pattern.get(p) == Some(&segment[s]) {
            p += 1;
            s += 1;
        } else if let Some((after, taken)) = star {
            star = Some((after, taken + 1));
            p = after;
            s = taken + 1;
        } else {
            return false;
        }
    }

    p == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::{matches, validate_only_contains};

    #[test]
    fn val_2_fields_match_validate_only_patterns() {
        let cases = [
            ("email", "email", true),
            ("email", "name", false),
            ("email", "email_confirmation", false),
            ("address.city", "address.city", true),
            ("address", "address.city", false),
            ("address.city", "address", false),
            ("users.*", "users.0", true),
            ("users.*", "users.0.email", false),
            ("users.*.email", "users.1.email", true),
            ("users.*.email", "users.1.name", false),
            ("users.*", "users.", false),
            ("*", "email", true),
            ("user_*", "user_name", true),
            ("user_*", "user_", false),
            ("a*c*e", "abcde", true),
            ("a*c", "accc", true),
            ("a*c*e", "ace", false),
            ("", "email", false),
        ];

        for (pattern, field, expected) in cases {
            assert_eq!(
                matches(pattern.as_bytes(), field.as_bytes()),
                expected,
                "{pattern} vs {field}"
            );
        }
    }

    #[test]
    fn val_2_the_header_is_split_on_commas_without_trimming() {
        assert!(validate_only_contains("name,users.*.email", "users.2.email"));
        assert!(!validate_only_contains("name, email", "email"));
        assert!(!validate_only_contains("", "name"));
    }

    #[test]
    fn val_2_hostile_patterns_match_in_linear_time() {
        let pattern = format!("{}b", "*a".repeat(100));
        let segment = "a".repeat(10_000);

        assert!(!matches(pattern.as_bytes(), segment.as_bytes()));
    }
}
