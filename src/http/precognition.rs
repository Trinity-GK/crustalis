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
    if !is_precognitive_header(request.header("precognition")) {
        return Ok(next.run(request).await.with_header("vary", "Precognition"));
    }

    let only: Option<Vec<String>> = request.header("precognition-validate-only").map(|fields| {
        fields
            .split(',')
            .map(|field| field.trim().to_owned())
            .filter(|f| !f.is_empty())
            .collect()
    });

    let response = next.run(request).await;

    let response = match (response.status(), only) {
        (StatusCode::UNPROCESSABLE_ENTITY, Some(only)) => only_errors_for(response, &only).await?,
        _ => response,
    };

    Ok(response
        .with_header("precognition", "true")
        .with_header("vary", "Precognition"))
}

fn success() -> Response {
    StatusCode::NO_CONTENT
        .into_response()
        .with_header("precognition", "true")
        .with_header("precognition-success", "true")
        .with_header("vary", "Precognition")
}

fn is_precognitive_header<V: AsRef<[u8]>>(value: Option<V>) -> bool {
    value.is_some_and(|value| value.as_ref() == b"true")
}

/// Keeps only the errors for the requested fields (and their nested keys, like `tags.0`). When none
/// remain, the fields the user touched are valid, so the response becomes a Precognition success...
async fn only_errors_for(response: Response, only: &[String]) -> laravel::Result<Response> {
    let (parts, body) = response.into_http().into_parts();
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
        .filter(|(key, _)| {
            only.iter()
                .any(|field| *key == field || key.starts_with(&format!("{field}.")))
        })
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

    let mut parts = parts;
    parts.headers.remove("content-length");

    Ok(Response::from_http(http_response(parts, Body::from(json.to_string()))))
}

fn http_response(parts: laravel::axum::http::response::Parts, body: Body) -> laravel::axum::http::Response<Body> {
    laravel::axum::http::Response::from_parts(parts, body)
}
