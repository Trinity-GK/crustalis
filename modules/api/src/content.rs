//! Pages, posts and the other content types under `/api/v1/content/{type}`: the operations the AI
//! assistant's content tools perform (`cms_module_pages::tools`), through the same code, so the
//! same permissions, checks, approvals, audit entries and webhooks apply. Reads give an `ETag`, the
//! item's version, which an update sends back in `If-Match`. A token without `pages:publish`
//! never changes what visitors see: its edits to live pages wait for a publisher.

pub mod translations;

use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use cms_kernel::models::User;
use cms_kernel::support::queries::escape_like;
use cms_module_pages::models::{Page, PageLock, PageStatus};
use cms_module_pages::support::content_types::{self, Action, ContentType};
use cms_module_pages::support::editing::Saved;
use cms_module_pages::tools;

use crate::guard::require_scope;
use crate::idempotency::{self, Answer};
use crate::tokens::say;

/// The most items one list request returns.
pub const MOST_ITEMS: u64 = 100;

#[laravel::query]
pub struct Filters {
    status: Option<PageStatus>,
    search: Option<String>,
    limit: Option<u64>,
    /// The `next_cursor` of the page before.
    cursor: Option<String>,
}

/// Items of a type, newest first, `limit` (up to 100) at a time; `next_cursor` fetches the next
/// ones and is `null` after the last.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Params(kind): Params<String>,
    Query(filters): Query<Filters>,
) -> laravel::Result<Json<Value>> {
    require_scope(&user, "pages:read").await?;
    let kind = content_type(&kind)?;
    laravel::abort_unless(kind.allows(&user, Action::View).await?, 403)?;

    let mut query = Page::on_site().filter(Page::content_type.eq(kind.key) & Page::deleted_at.is_null());
    if let Some(status) = filters.status {
        query = query.filter(Page::status.eq(status));
    }
    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        let pattern = format!("%{}%", escape_like(search));
        query = query.filter(Page::title.like(pattern.clone()) | Page::slug.like(pattern));
    }
    if let Some(cursor) = filters.cursor.as_deref() {
        let before: u64 = cursor
            .parse()
            .map_err(|_| laravel::abort_with(400, say("That cursor isn't one this API gave out.", &[])))?;
        query = query.filter(Page::id.lt(before));
    }

    let limit = filters.limit.unwrap_or(20).clamp(1, MOST_ITEMS);
    let mut pages = query.order_by(Page::id.desc()).limit(limit + 1).get().await?;
    let more = pages.len() as u64 > limit;
    pages.truncate(limit as usize);
    let next_cursor = more.then(|| pages.last().map(|page| page.id.to_string())).flatten();

    Ok(Json(json!({
        "type": kind.key,
        "items": pages.iter().map(tools::summary).collect::<Vec<_>>(),
        "next_cursor": next_cursor,
    })))
}

/// One item with its body, fields, translations and what the content checks find. Answers `304`
/// when `If-None-Match` holds its current `ETag`.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params((kind, id)): Params<(String, u64)>,
    request: Request,
) -> laravel::Result<Response> {
    require_scope(&user, "pages:read").await?;
    located(&kind, id).await?;
    let item = tools::run("content_get", &user, json!({ "id": id })).await?;
    let tag = etag(&item["version"]);

    let unchanged = request
        .header("if-none-match")
        .is_some_and(|sent| sent.split(',').any(|sent| same_tag(sent, &tag)));
    if unchanged {
        return Ok(StatusCode::NOT_MODIFIED.into_response().with_header("etag", tag));
    }
    Ok(Json(item).into_response().with_header("etag", tag))
}

/// Creates an item, as a draft unless `status` is `published` (which needs `pages:publish`).
/// Answers `201` with the item, its `ETag` and `Location`. An `Idempotency-Key` makes retries safe.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(kind): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    require_scope(&user, "pages:write").await?;
    let kind = content_type(&kind)?;
    let mut body = object(request.json::<Value>()?)?;
    if body.get("status").and_then(Value::as_str) == Some("published") {
        require_scope(&user, "pages:publish").await?;
    }
    body.remove("type");
    let sent = Value::Object(body.clone());

    idempotency::once(&request, &sent, || async move {
        body.insert("type".to_owned(), json!(kind.key));
        let created = tools::run("content_create", &user, Value::Object(body)).await?;
        let id = created["created"]["id"]
            .as_u64()
            .ok_or_else(|| laravel::Error::msg("content_create answered without an id"))?;
        let item = tools::run("content_get", &user, json!({ "id": id })).await?;
        let tag = etag(&item["version"]);
        Ok(Answer::new(201, item)
            .header("etag", tag)
            .header("location", format!("/api/v1/content/{}/{id}", kind.key)))
    })
    .await
}

/// Changes what the body holds and keeps the rest. Needs the item's `ETag` in `If-Match` (`*`
/// overwrites whatever is saved); a stale one gets `412`. Changing `status` needs `pages:publish`.
/// Without it, changes to a live item wait for approval (`"result": "sent_for_approval"`).
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params((kind, id)): Params<(String, u64)>,
    request: Request,
) -> laravel::Result<Response> {
    require_scope(&user, "pages:write").await?;
    let page = located(&kind, id).await?;
    let version = match if_match(&request)? {
        Precondition::Missing => {
            return Err(laravel::abort_with(
                428,
                say(
                    "Send the item's ETag in If-Match, so a newer edit isn't overwritten.",
                    &[],
                ),
            ));
        }
        Precondition::Any => None,
        Precondition::Version(version) => Some(version),
    };

    let mut body = object(request.json::<Value>()?)?;
    for key in ["id", "type", "version"] {
        body.remove(key);
    }
    let status_changes = body.get("status").is_some_and(|status| *status != json!(page.status));
    if status_changes {
        require_scope(&user, "pages:publish").await?;
    }
    let review = !holds(&user, "pages:publish").await;

    body.insert("id".to_owned(), json!(id));
    if let Some(version) = version {
        body.insert("version".to_owned(), json!(version));
    }
    let saved = match tools::edit(&user, Value::Object(body), review).await {
        Ok((saved, _)) => saved,
        Err(error) => return Err(conflict(error, &page, &user).await),
    };

    let item = tools::run("content_get", &user, json!({ "id": id })).await?;
    let tag = etag(&item["version"]);
    Ok(Json(json!({ "result": result(saved), "item": item }))
        .into_response()
        .with_header("etag", tag))
}

/// Moves the item to the trash, where staff can restore it for 30 days. With `If-Match`, only if
/// nobody changed it since.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((kind, id)): Params<(String, u64)>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    require_scope(&user, "pages:delete").await?;
    let page = located(&kind, id).await?;
    if let Precondition::Version(version) = if_match(&request)?
        && version != page.updated_at
    {
        return Err(stale());
    }

    let trashed = tools::run("content_trash", &user, json!({ "id": id })).await?;
    Ok(Json(trashed))
}

/// What a save did, for answers: `saved`, or `sent_for_approval` when a publisher has to approve it.
pub fn result(saved: Saved) -> &'static str {
    match saved {
        Saved::Saved => "saved",
        Saved::Proposed => "sent_for_approval",
    }
}

/// Whether the token may use `scope`, without refusing the request when it may not.
pub async fn holds(user: &User, scope: &str) -> bool {
    require_scope(user, scope).await.is_ok()
}

fn content_type(key: &str) -> laravel::Result<&'static ContentType> {
    content_types::find(key)
        .ok_or_else(|| laravel::abort_with(404, say("There's no content type \":type\".", &[("type", key)])))
}

/// An item of type `kind` on this site and not in the trash, or `404`.
pub async fn located(kind: &str, id: u64) -> laravel::Result<Page> {
    Page::on_site()
        .filter(Page::content_type.eq(kind) & Page::deleted_at.is_null())
        .find(id)
        .await?
        .ok_or_else(|| laravel::abort(404))
}

pub fn object(body: Value) -> laravel::Result<Map<String, Value>> {
    match body {
        Value::Object(map) => Ok(map),
        _ => Err(laravel::abort_with(422, say("The body must be a JSON object.", &[]))),
    }
}

/// An `ETag` for a version (an `updated_at`).
pub fn etag(version: &Value) -> String {
    format!("\"{}\"", version.as_str().unwrap_or_default())
}

fn same_tag(sent: &str, tag: &str) -> bool {
    let sent = sent.trim();
    sent == "*" || sent.trim_start_matches("W/") == tag
}

pub enum Precondition {
    Missing,
    /// `If-Match: *`: whatever is saved.
    Any,
    Version(Timestamp),
}

/// The version in `If-Match`. One this API never gave can't match anything, so it gets `412`.
pub fn if_match(request: &Request) -> laravel::Result<Precondition> {
    let Some(sent) = request.header("if-match").map(str::trim) else {
        return Ok(Precondition::Missing);
    };
    if sent == "*" {
        return Ok(Precondition::Any);
    }
    let version = sent.trim_start_matches("W/").trim_matches('"');
    serde_json::from_value(json!(version))
        .map(Precondition::Version)
        .map_err(|_| stale())
}

pub fn stale() -> laravel::Error {
    laravel::abort_with(
        412,
        say(
            "Someone else saved this after the version in If-Match. Load it again and resend your changes.",
            &[],
        ),
    )
}

/// The editor's refusals as HTTP says them: `412` for a version someone else saved over, `409`
/// while someone holds the item's editing lock in the admin.
pub async fn conflict(error: laravel::Error, page: &Page, user: &User) -> laravel::Error {
    let Some(invalid) = error.downcast_ref::<InvalidInput>() else {
        return error;
    };
    if invalid.errors().contains_key("version") {
        return stale();
    }
    if !invalid.errors().contains_key("lock") {
        return error;
    }
    let message = match PageLock::other_holder(page, user).await.ok().flatten() {
        Some(holder) => say(
            ":name is editing this in the admin. Try again when they're done.",
            &[("name", &holder.name)],
        ),
        None => say(
            "Someone is editing this in the admin. Try again when they're done.",
            &[],
        ),
    };
    laravel::abort_with(409, message)
}
