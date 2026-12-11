//! `/plugins/{id}/…`: the pages a plugin's code answers on the site, when it declares `routes`.
//! The plugin sees the method, path, query, body and a few harmless headers, never cookies or
//! credentials, and may answer JSON, plain text or CSV, so its responses can't run script on the
//! site's origin.

use laravel::http::Method;
use laravel::prelude::*;

use crate::registry;
use crate::runtime::types;

const HEADERS: &[&str] = &[
    "accept",
    "accept-language",
    "content-type",
    "if-none-match",
    "user-agent",
];
const CONTENT_TYPES: &[&str] = &["application/json", "text/plain", "text/csv"];

/// `/plugins/{id}`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    answer(request).await
}

/// `GET /plugins/{id}/…`.
pub async fn show(request: Request) -> laravel::Result<Response> {
    answer(request).await
}

/// `POST /plugins/{id}/…`.
pub async fn store(request: Request) -> laravel::Result<Response> {
    answer(request).await
}

/// Hands the request to the plugin named in the path, when it's on for this site.
async fn answer(request: Request) -> laravel::Result<Response> {
    let rest = request.path().strip_prefix("/plugins/").unwrap_or_default();
    let (id, path) = rest.split_once('/').map_or((rest, ""), |(id, path)| (id, path));
    let active = registry::here().into_iter().find(|active| {
        active.plugin.manifest.id == id && active.plugin.manifest.code.as_ref().is_some_and(|code| code.routes)
    });
    let Some(active) = active else {
        laravel::abort!(404);
    };
    let Some(code) = &active.plugin.code else {
        laravel::abort!(404);
    };

    let method = request.method();
    let incoming = types::Request {
        method: method.as_str().to_owned(),
        path: format!("/{path}"),
        query: request.uri().query().unwrap_or_default().to_owned(),
        headers: HEADERS
            .iter()
            .filter_map(|name| Some(((*name).to_owned(), request.header(*name)?.to_owned())))
            .collect(),
        body: match *method {
            Method::GET | Method::HEAD => Vec::new(),
            _ => request.content().map(|body| body.to_vec()).unwrap_or_default(),
        },
    };

    let Some(answer) = code.handle_request(&active.caller, incoming).await else {
        return Ok("The plugin couldn't answer."
            .into_response()
            .with_status(503)
            .with_header("content-type", "text/plain; charset=utf-8"));
    };
    let media_type = answer
        .content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !CONTENT_TYPES.contains(&media_type.as_str()) || !(200..=599).contains(&answer.status) {
        tracing::warn!(
            plugin = id,
            content_type = answer.content_type,
            status = answer.status,
            "plugin answered with a response the CMS doesn't send"
        );
        return Ok("The plugin answered with something the site can't send."
            .into_response()
            .with_status(502)
            .with_header("content-type", "text/plain; charset=utf-8"));
    }

    Ok(answer
        .body
        .into_response()
        .with_status(answer.status)
        .with_header("content-type", format!("{media_type}; charset=utf-8"))
        .with_header("x-content-type-options", "nosniff"))
}
