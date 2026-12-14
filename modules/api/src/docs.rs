//! The token API's OpenAPI 3.1 description: `/api/openapi.json` for tools (Postman, Insomnia,
//! client generators) and `/api/docs` for people. `tests/mod.rs` checks it against what the
//! endpoints really return, so it can't drift.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::support::{seo, settings};

use crate::problem::CONTENT_TYPE as PROBLEM;
use crate::scopes;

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
    let base = seo::site_base();
    let scopes: serde_json::Map<String, Value> = crate::scopes::all(&laravel::config())
        .iter()
        .map(|scope| (scope.key.to_owned(), json!(scope.title)))
        .collect();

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
    // What a write can answer besides those.
    let write_errors = |status: &str, ok: Value, extra: &[(&str, &str)]| {
        let mut responses = errors.clone();
        responses[status] = ok;
        responses["404"] = problem("No such item of this type on this site (or it's in the trash).");
        responses["413"] = problem("The body is larger than 1 MB.");
        responses["422"] = problem("Invalid input; `errors` lists each field's messages.");
        for (status, description) in extra {
            responses[*status] = problem(description);
        }
        responses
    };
    let kind = json!({
        "name": "type", "in": "path", "required": true,
        "description": "A content type key: `page`, `post`, or another type the site has.",
        "schema": { "type": "string", "examples": ["page", "post"] },
    });
    let id = json!({ "name": "id", "in": "path", "required": true, "schema": { "type": "integer" } });
    let if_match = |required: bool, what: &str| {
        json!({
            "name": "If-Match", "in": "header", "required": required,
            "description": format!("The ETag of {what}, or `*` to overwrite whatever is saved."),
            "schema": { "type": "string" },
        })
    };
    let item = |description: &str| {
        json!({
            "description": description,
            "headers": { "ETag": { "description": "The item's version, for If-Match.", "schema": { "type": "string" } } },
            "content": json_of(json!({ "$ref": "#/components/schemas/ContentItem" })),
        })
    };
    let changes = |required: &[&str]| {
        json!({
            "required": true,
            "content": json_of(json!({ "allOf": [{ "$ref": "#/components/schemas/ContentChanges" }], "required": required })),
        })
    };

    let mut document = json!({
        "openapi": "3.1.0",
        "info": {
            "title": format!("{} API", site.site_name),
            "version": env!("CARGO_PKG_VERSION"),
            "description": "JSON API. Create a personal access token at /settings/api-tokens and send it as `Authorization: Bearer cms_…`, or sign people in with an app staff registered (OAuth 2.1 with PKCE). A token works on the site it was made on, and its scopes decide which endpoints it may call. Errors are problem details (RFC 9457).",
        },
        "servers": [{ "url": format!("{base}/api") }],
        "security": [{ "token": [] }, { "app": [] }],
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
                "app": {
                    "type": "oauth2",
                    "description": "An app staff registered under Admin → Settings → API. It has no secret: the authorization code needs PKCE (S256), and `resource` should name this API.",
                    "flows": {
                        "authorizationCode": {
                            "authorizationUrl": format!("{base}/oauth/authorize"),
                            "tokenUrl": format!("{base}/api/oauth/token"),
                            "refreshUrl": format!("{base}/api/oauth/token"),
                            "scopes": scopes,
                        },
                    },
                },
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
    });

    // In parts, which keeps each json! within the macro's recursion limit.
    let content_paths = json!({
    "/v1/content/{type}": {
        "get": {
            "summary": "List items of a type",
            "description": "Needs `pages:read`. Newest first, `limit` (up to 100) at a time; pass `next_cursor` as `cursor` for the next ones.",
            "x-scope": "pages:read",
            "parameters": [
                kind,
                { "name": "status", "in": "query", "schema": { "type": "string", "enum": ["draft", "published"] } },
                { "name": "search", "in": "query", "description": "In titles and slugs.", "schema": { "type": "string" } },
                { "name": "limit", "in": "query", "schema": { "type": "integer", "minimum": 1, "maximum": 100, "default": 20 } },
                { "name": "cursor", "in": "query", "schema": { "type": "string" } },
            ],
            "responses": with_errors(json!({
                "description": "A page of items.",
                "content": json_of(json!({ "$ref": "#/components/schemas/ContentList" })),
            })),
        },
        "post": {
            "summary": "Create an item",
            "description": "Needs `pages:write`, and `pages:publish` to create it published. A draft unless `status` is `published`; the slug comes from the title when left out. Send an `Idempotency-Key` to make retries safe: the same key within 24 hours answers as the first time.",
            "x-scope": "pages:write",
            "parameters": [
                kind,
                { "name": "Idempotency-Key", "in": "header", "description": "1 to 255 characters, new for each request.", "schema": { "type": "string" } },
            ],
            "requestBody": changes(&["title", "body"]),
            "responses": write_errors("201", item("The new item. `Location` says where it lives."), &[
                ("400", "An Idempotency-Key that's empty or longer than 255 characters."),
                ("409", "A request with this Idempotency-Key is still running."),
            ]),
        },
    },
    "/v1/content/{type}/{id}": {
        "get": {
            "summary": "Read an item",
            "description": "Needs `pages:read`. Its Markdown body, fields, translations (each with its own version) and what the content checks find. Send its ETag in `If-None-Match` to get `304` while it's unchanged.",
            "x-scope": "pages:read",
            "parameters": [kind, id],
            "responses": with_errors(item("The item.")),
        },
        "patch": {
            "summary": "Change an item",
            "description": "Needs `pages:write`, and `pages:publish` to change `status`. Send only what changes. Without `pages:publish`, changes to a live item wait for an editor's approval (`sent_for_approval`).",
            "x-scope": "pages:write",
            "parameters": [kind, id, if_match(true, "the item")],
            "requestBody": changes(&[]),
            "responses": write_errors("200", json!({
                "description": "What happened, and the item as it is now.",
                "content": json_of(json!({ "$ref": "#/components/schemas/ContentSaved" })),
            }), &[
                ("409", "Someone is editing the item in the admin."),
                ("412", "Someone saved the item after the version in If-Match."),
                ("428", "No If-Match."),
            ]),
        },
        "delete": {
            "summary": "Move an item to the trash",
            "description": "Needs `pages:delete`. Staff can restore it from the trash for 30 days.",
            "x-scope": "pages:delete",
            "parameters": [kind, id, if_match(false, "the item")],
            "responses": write_errors("200", json!({
                "description": "The item as it went to the trash.",
                "content": json_of(json!({
                    "type": "object",
                    "required": ["trashed"],
                    "properties": { "trashed": { "$ref": "#/components/schemas/ContentSummary" } },
                })),
            }), &[("412", "Someone saved the item after the version in If-Match.")]),
        },
    },
    "/v1/content/{type}/{id}/translations/{locale}": {
        "put": {
            "summary": "Translate an item",
            "description": "Needs `pages:write`. Creates or replaces the item's translation into one of the site's languages. Without `pages:publish`, a translation of a live item waits for approval.",
            "x-scope": "pages:write",
            "parameters": [
                kind,
                id,
                { "name": "locale", "in": "path", "required": true, "schema": { "type": "string", "examples": ["ja"] } },
                if_match(false, "the translation (its `version`); leave out for a new translation"),
            ],
            "requestBody": {
                "required": true,
                "content": json_of(json!({ "$ref": "#/components/schemas/TranslationInput" })),
            },
            "responses": write_errors("200", json!({
                "description": "What happened, and the translation as it is now (`null` while it waits for approval).",
                "headers": { "ETag": { "description": "The translation's version.", "schema": { "type": "string" } } },
                "content": json_of(json!({ "$ref": "#/components/schemas/TranslationSaved" })),
            }), &[
                ("409", "Someone is editing the item in the admin."),
                ("412", "The translation changed after the version in If-Match, or exists and If-Match is missing."),
            ]),
        },
    },
    });
    let content_item = json!({
        "type": "object",
        "description": "Everything in ContentSummary, and:",
        "required": [
            "id", "type", "title", "slug", "status", "live", "path", "published_at", "updated_at",
            "version", "excerpt", "body", "seo_title", "seo_description", "seo_image_id", "noindex",
            "parent_id", "tags", "fields", "translations", "pending_changes", "checks",
        ],
        "properties": {
            "id": { "type": "integer" },
            "type": { "type": "string" },
            "title": { "type": "string" },
            "slug": { "type": "string" },
            "status": { "type": "string", "enum": ["draft", "published"] },
            "live": { "type": "boolean" },
            "path": { "type": "string" },
            "published_at": { "type": ["string", "null"], "format": "date-time" },
            "updated_at": { "type": "string", "format": "date-time" },
            "version": { "type": "string", "description": "The same as the ETag, without quotes." },
            "excerpt": { "type": ["string", "null"] },
            "body": { "type": "string", "description": "Markdown." },
            "seo_title": { "type": ["string", "null"] },
            "seo_description": { "type": ["string", "null"] },
            "seo_image_id": { "type": ["integer", "null"] },
            "noindex": { "type": "boolean" },
            "parent_id": { "type": ["integer", "null"] },
            "tags": { "type": "array", "items": { "type": "string" } },
            "fields": { "type": "object", "description": "Pages: module fields as {module: {key: value}}. Other types: the type's fields." },
            "translations": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "locale": { "type": "string" },
                        "title": { "type": "string" },
                        "slug": { "type": "string" },
                        "version": { "type": "string", "description": "For If-Match when replacing it." },
                        "fields": {},
                    },
                },
            },
            "pending_changes": { "type": "integer", "description": "Changes waiting for approval." },
            "checks": {
                "type": "array",
                "description": "What the SEO, readability and link checks find, as editors see it, in the request's language. Publishing is refused while any is an error.",
                "items": {
                    "type": "object",
                    "required": ["rule", "severity", "message", "hint"],
                    "properties": {
                        "rule": { "type": "string", "examples": ["seo.title_length"] },
                        "severity": { "type": "string", "enum": ["warning", "error"] },
                        "message": { "type": "string" },
                        "hint": { "type": "string" },
                    },
                },
            },
        },
    });
    let content_schemas = json!({
        "ContentSummary": {
            "type": "object",
            "required": ["id", "type", "title", "slug", "status", "live", "path", "published_at", "updated_at"],
            "properties": {
                "id": { "type": "integer" },
                "type": { "type": "string", "examples": ["page"] },
                "title": { "type": "string" },
                "slug": { "type": "string" },
                "status": { "type": "string", "enum": ["draft", "published"] },
                "live": { "type": "boolean", "description": "Published, and its time has come." },
                "path": { "type": "string", "examples": ["/pages/about"] },
                "published_at": { "type": ["string", "null"], "format": "date-time" },
                "updated_at": { "type": "string", "format": "date-time" },
            },
        },
        "ContentList": {
            "type": "object",
            "required": ["type", "items", "next_cursor"],
            "properties": {
                "type": { "type": "string" },
                "items": { "type": "array", "items": { "$ref": "#/components/schemas/ContentSummary" } },
                "next_cursor": { "type": ["string", "null"], "description": "For the next ones; `null` after the last." },
            },
        },
        "ContentChanges": {
            "type": "object",
            "properties": {
                "title": { "type": "string", "maxLength": 255 },
                "slug": { "type": "string", "description": "Lowercase letters, digits and single dashes." },
                "body": { "type": "string", "description": "Markdown; may use the site's blocks." },
                "excerpt": { "type": ["string", "null"], "maxLength": 500 },
                "status": { "type": "string", "enum": ["draft", "published"] },
                "published_at": { "type": ["string", "null"], "format": "date-time", "description": "A future time schedules it." },
                "seo_title": { "type": ["string", "null"], "maxLength": 120 },
                "seo_description": { "type": ["string", "null"], "maxLength": 300 },
                "noindex": { "type": "boolean" },
                "parent_id": { "type": ["integer", "null"], "description": "Pages only: the page it sits under." },
                "tags": { "type": "array", "items": { "type": "string" }, "maxItems": 10 },
                "fields": { "type": "object" },
            },
        },
        "ContentSaved": {
            "type": "object",
            "required": ["result", "item"],
            "properties": {
                "result": { "type": "string", "enum": ["saved", "sent_for_approval"] },
                "item": { "$ref": "#/components/schemas/ContentItem" },
            },
        },
        "TranslationInput": {
            "type": "object",
            "required": ["title", "slug", "body"],
            "properties": {
                "title": { "type": "string", "maxLength": 255 },
                "slug": { "type": "string", "description": "Unique per language." },
                "body": { "type": "string", "description": "Markdown." },
                "excerpt": { "type": "string", "maxLength": 500 },
                "fields": { "type": "object", "description": "The type's text fields in this language." },
            },
        },
        "TranslationSaved": {
            "type": "object",
            "required": ["result", "locale", "translation"],
            "properties": {
                "result": { "type": "string", "enum": ["saved", "sent_for_approval"] },
                "locale": { "type": "string" },
                "translation": { "type": ["object", "null"] },
            },
        },
    });
    extend(&mut document["paths"], content_paths);
    extend(&mut document["components"]["schemas"], content_schemas);

    let mut upload_errors = errors.clone();
    upload_errors["201"] = json!({
        "description": "The file in the library.",
        "content": json_of(json!({ "$ref": "#/components/schemas/MediaFile" })),
    });
    upload_errors["409"] = problem("A request with this Idempotency-Key is still running.");
    upload_errors["413"] = problem("The body is larger than 11 MB.");
    upload_errors["422"] =
        problem("No file, one larger than 10 MB, or one the library doesn't take; `errors.file` says which.");
    let media_paths = json!({
        "/v1/media": {
            "post": {
                "summary": "Upload a file",
                "description": "Needs `media:write`. Adds an image or a document to the media library with the library's checks: documents are recognised by their content, and images are saved again without their metadata (GPS position included). Send an `Idempotency-Key` to make retries safe.",
                "x-scope": "media:write",
                "parameters": [
                    { "name": "Idempotency-Key", "in": "header", "description": "1 to 255 characters, new for each request.", "schema": { "type": "string" } },
                ],
                "requestBody": {
                    "required": true,
                    "content": { "multipart/form-data": { "schema": {
                        "type": "object",
                        "required": ["file"],
                        "properties": {
                            "file": { "type": "string", "format": "binary", "description": "Up to 10 MB: an image (JPEG, PNG, GIF or WebP) or a document such as a PDF." },
                            "alt": { "type": "string", "maxLength": 255, "description": "The image's description for people who can't see it." },
                            "folder_id": { "type": "integer", "description": "A folder of the library; left out, or one that doesn't exist, puts it at the top." },
                        },
                    } } },
                },
                "responses": upload_errors,
            },
        },
    });
    let media_file = json!({
        "type": "object",
        "required": ["id", "original_name", "mime", "size", "width", "height", "alt", "folder_id", "urls", "created_at"],
        "properties": {
            "id": { "type": "integer", "description": "For a page's or field's image." },
            "original_name": { "type": "string" },
            "mime": { "type": "string", "examples": ["image/jpeg", "application/pdf"] },
            "size": { "type": "integer", "description": "Bytes, of the saved original." },
            "width": { "type": "integer", "description": "0 for documents." },
            "height": { "type": "integer" },
            "alt": { "type": ["string", "null"] },
            "folder_id": { "type": ["integer", "null"] },
            "urls": {
                "type": "object",
                "properties": {
                    "original": { "type": "string" },
                    "large": { "type": "string" },
                    "thumb": { "type": "string" },
                },
            },
            "created_at": { "type": "string", "format": "date-time" },
        },
    });
    extend(&mut document["paths"], media_paths);
    document["components"]["schemas"]["MediaFile"] = media_file;

    if scopes::find("comments:moderate").is_some() {
        extend(&mut document["paths"], comment_paths(&errors, &problem));
    }
    document["components"]["schemas"]["ContentItem"] = content_item;
    Ok(document)
}

fn extend(target: &mut Value, more: Value) {
    if let (Some(target), Value::Object(more)) = (target.as_object_mut(), more) {
        target.extend(more);
    }
}

fn json_of(schema: Value) -> Value {
    json!({ "application/json": { "schema": schema } })
}

/// The moderation queue's endpoints, while the comments module is on.
fn comment_paths(errors: &Value, problem: &dyn Fn(&str) -> Value) -> Value {
    let mut listed = errors.clone();
    listed["200"] = json!({
        "description": "The comments, the pages they're on, and how many have each status.",
        "content": json_of(json!({
            "type": "object",
            "required": ["status", "counts", "items"],
            "properties": {
                "status": { "type": "string" },
                "counts": { "type": "object", "description": "How many comments are pending, approved and spam." },
                "items": { "type": "array", "items": { "type": "object" } },
            },
        })),
    });
    let mut moderated = errors.clone();
    moderated["200"] = json!({
        "description": "The comment's new status.",
        "content": json_of(json!({
            "type": "object",
            "required": ["id", "status", "approved_at"],
            "properties": {
                "id": { "type": "integer" },
                "status": { "type": "string", "enum": ["pending", "approved", "spam"] },
                "approved_at": { "type": ["string", "null"], "format": "date-time" },
            },
        })),
    });
    moderated["404"] = problem("No such comment on this site's pages.");
    moderated["422"] = problem("The status must be approved, spam or pending.");

    json!({
        "/v1/comments": {
            "get": {
                "summary": "List comments to moderate",
                "description": "Needs `comments:moderate`. Comments with a status, `pending` (the moderation queue) by default, newest first.",
                "x-scope": "comments:moderate",
                "parameters": [
                    { "name": "status", "in": "query", "schema": { "type": "string", "enum": ["pending", "approved", "spam"] } },
                    { "name": "limit", "in": "query", "schema": { "type": "integer", "minimum": 1, "maximum": 100, "default": 20 } },
                    { "name": "offset", "in": "query", "schema": { "type": "integer", "minimum": 0 } },
                ],
                "responses": listed,
            },
        },
        "/v1/comments/{id}": {
            "patch": {
                "summary": "Moderate a comment",
                "description": "Needs `comments:moderate`. `approved` shows it on its page, `spam` hides it as spam, `pending` holds it for moderation again. Each change is in the audit log.",
                "x-scope": "comments:moderate",
                "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "integer" } }],
                "requestBody": {
                    "required": true,
                    "content": json_of(json!({
                        "type": "object",
                        "required": ["status"],
                        "properties": { "status": { "type": "string", "enum": ["approved", "spam", "pending"] } },
                    })),
                },
                "responses": moderated,
            },
        },
    })
}
