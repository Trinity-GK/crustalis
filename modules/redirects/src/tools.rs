//! The assistant's tools for Admin → Redirects and the 404 log, through the same checks.

use laravel::validation::Validate;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::MANAGE;
use crate::admin::redirects::{RedirectInput, add, page_moves, remove};
use crate::models::{NOT_FOUND_RETENTION_DAYS, NotFoundPath, SiteRedirect};
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "redirects_list",
        title: "List redirects",
        description: "Lists the redirects staff added (from a path to a path or address, 301 or 302, with how often each was used) and the old page addresses that follow renamed pages automatically.",
        input: r#"{"type":"object","properties":{}}"#,
        effect: Effect::Read,
        permission: Some(MANAGE),
        run: list,
    },
    Tool {
        name: "redirects_create",
        title: "Add a redirect",
        description: "Sends visitors from a path on this site that no page answers to another path or a full http(s) address. Refused for system paths, a path that already redirects, and chains or loops. Renamed pages don't need one; they redirect automatically.",
        input: r#"{"type":"object","properties":{"from_path":{"type":"string","maxLength":255,"description":"A path starting with /."},"to":{"type":"string","maxLength":2048,"description":"A path starting with / or a full http(s) address."},"status":{"type":"integer","enum":[301,302],"description":"301 permanent (default) or 302 temporary."},"note":{"type":"string","maxLength":500}},"required":["from_path","to"]}"#,
        effect: Effect::Write,
        permission: Some(MANAGE),
        run: create,
    },
    Tool {
        name: "redirects_delete",
        title: "Remove a redirect",
        description: "Removes a redirect staff added, by its id from redirects_list. Visitors to its path get a 404 again unless a page answers there.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"}},"required":["id"]}"#,
        effect: Effect::Remove,
        permission: Some(MANAGE),
        run: delete,
    },
    Tool {
        name: "redirects_not_found",
        title: "Read the 404 log",
        description: "Lists public paths visitors asked for that don't exist, most asked for first, with when they were last asked for. Use it to find broken links worth a redirect (redirects_create).",
        input: r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":100},"offset":{"type":"integer","minimum":0}}}"#,
        effect: Effect::Read,
        permission: Some(MANAGE),
        run: not_found,
    },
];

#[derive(Deserialize)]
struct Id {
    id: u64,
}

#[derive(Deserialize)]
struct Page {
    limit: Option<u64>,
    offset: Option<u64>,
}

fn list(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let redirects = SiteRedirect::on_site().order_by(SiteRedirect::from_path).get().await?;
        Ok(json!({ "redirects": redirects, "page_moves": page_moves().await? }))
    })
}

fn create(user: &User, mut input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        if let Some(fields) = input.as_object_mut() {
            fields.entry("status").or_insert(json!(301));
        }
        let input: RedirectInput = args(input)?;
        input.validate().await?;
        let redirect = add(user, &input).await?;
        Ok(json!({ "created": redirect }))
    })
}

fn delete(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Id { id } = args(input)?;
        let redirect = SiteRedirect::on_site()
            .filter(SiteRedirect::id.eq(id))
            .first()
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        let from_path = redirect.from_path.clone();
        remove(user, redirect).await?;
        Ok(json!({ "removed": { "id": id, "from_path": from_path } }))
    })
}

fn not_found(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let page: Page = args(input)?;
        let total = NotFoundPath::on_site().count().await?;
        let paths: Vec<Value> = NotFoundPath::on_site()
            .order_by(NotFoundPath::hits.desc())
            .order_by(NotFoundPath::updated_at.desc())
            .offset(page.offset.unwrap_or(0))
            .limit(limit(page.limit))
            .get()
            .await?
            .into_iter()
            .map(|path| json!({ "id": path.id, "path": path.path, "hits": path.hits, "first_seen": path.created_at, "last_seen": path.updated_at }))
            .collect();
        Ok(json!({ "total": total, "kept_for_days": NOT_FOUND_RETENTION_DAYS, "paths": paths }))
    })
}
