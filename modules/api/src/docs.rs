//! The token API's OpenAPI 3.1 description: `/api/openapi.json` for tools (Postman, Insomnia,
//! client generators) and `/api/docs` for people. `tests/mod.rs` checks it against what the
//! endpoints really return, so it can't drift.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::support::{seo, settings};

use crate::problem::CONTENT_TYPE as PROBLEM;

pub async fn index() -> laravel::Result<Json<Value>> {
    Ok(Json(document().await?))
}

pub async fn show() -> laravel::Result<Page> {
    seo::describe("API", Some("Endpoints of the JSON API.")).await?;

    Ok(inertia::render("ApiDocs", props! { "spec" => document().await? }))
}

/// The OpenAPI document. Keep it in step with `endpoints.rs` (the tests compare them).
pub async fn document() -> laravel::Result<Value> {
    let site = settings::current().await?;

    let problem = |description: &str| {
        json!({
            "description": description,
            "content": { PROBLEM: { "schema": { "$ref": "#/components/schemas/Problem" } } },
        })
    };
    let errors = json!({
        "401": problem("No token, or an expired or revoked one, or one made on another site."),
        "403": problem("The token doesn't have this endpoint's scope, or its owner's role no longer allows it."),
        "429": problem("More than 60 requests a minute."),
    });
    let with_errors = |ok: Value| {
        let mut responses = errors.clone();
        responses["200"] = ok;
        responses
    };

    Ok(json!({
        "openapi": "3.1.0",
        "info": {
            "title": format!("{} API", site.site_name),
            "version": env!("CARGO_PKG_VERSION"),
            "description": "JSON API. Create a personal access token at /settings/api-tokens and send it as `Authorization: Bearer cms_…`. A token works on the site it was made on, and its scopes decide which endpoints it may call. Errors are problem details (RFC 9457).",
        },
        "servers": [{ "url": format!("{}/api", seo::site_base()) }],
        "security": [{ "token": [] }],
        "paths": {
            "/version": {
                "get": {
                    "summary": "Framework version",
                    "security": [],
                    "responses": {
                        "200": { "description": "The Laravel for Rust version.", "content": json_of(json!({
                            "type": "object",
                            "required": ["laravel"],
                            "properties": { "laravel": { "type": "string" } },
                        })) },
                    },
                },
            },
            "/v1/me": {
                "get": {
                    "summary": "The token's owner",
                    "description": "Needs the `profile:read` scope.",
                    "x-scope": "profile:read",
                    "responses": with_errors(json!({
                        "description": "The signed-in user.",
                        "content": json_of(json!({ "$ref": "#/components/schemas/ApiUser" })),
                    })),
                },
            },
            "/v1/pages": {
                "get": {
                    "summary": "Published pages",
                    "description": "Needs the `pages:read` scope. The newest 100 live pages, bodies rendered to sanitized HTML.",
                    "x-scope": "pages:read",
                    "responses": with_errors(json!({
                        "description": "Live pages, newest first.",
                        "content": json_of(json!({ "type": "array", "items": { "$ref": "#/components/schemas/ApiPage" } })),
                    })),
                },
            },
        },
        "components": {
            "securitySchemes": {
                "token": { "type": "http", "scheme": "bearer", "description": "A personal access token (cms_…)." },
            },
            "schemas": {
                "Problem": {
                    "type": "object",
                    "description": "What went wrong (RFC 9457).",
                    "required": ["type", "title", "status"],
                    "properties": {
                        "type": { "type": "string", "examples": ["about:blank"] },
                        "title": { "type": "string", "examples": ["Forbidden"] },
                        "status": { "type": "integer", "examples": [403] },
                        "detail": { "type": "string", "examples": ["This token doesn't have the pages:read scope."] },
                        "errors": {
                            "type": "object",
                            "description": "For 422: each field's messages.",
                            "additionalProperties": { "type": "array", "items": { "type": "string" } },
                        },
                    },
                },
                "ApiUser": {
                    "type": "object",
                    "required": ["id", "name", "email", "role"],
                    "properties": {
                        "id": { "type": "integer" },
                        "name": { "type": "string" },
                        "email": { "type": "string", "format": "email" },
                        "role": { "type": "string", "examples": ["user", "editor", "admin"] },
                    },
                },
                "ApiPage": {
                    "type": "object",
                    "required": ["id", "title", "slug", "excerpt", "bodyHtml", "publishedAt"],
                    "properties": {
                        "id": { "type": "integer" },
                        "title": { "type": "string" },
                        "slug": { "type": "string" },
                        "excerpt": { "type": ["string", "null"] },
                        "bodyHtml": { "type": "string", "description": "Sanitized HTML." },
                        "publishedAt": { "type": ["string", "null"], "format": "date-time" },
                    },
                },
            },
        },
    }))
}

fn json_of(schema: Value) -> Value {
    json!({ "application/json": { "schema": schema } })
}
