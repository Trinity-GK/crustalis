//! The assistant's tools for the moderation queue: the same queue and moderation as Admin →
//! Comments, on this site's pages only.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::MODERATE;
use crate::admin::{counts, here, moderate, on_site, parents_of, row};
use crate::models::{Comment, Status};
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};
use cms_module_pages::models::Page;

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "comments_list",
        title: "List comments",
        description: "Lists comments on this site's pages with a status (pending, the moderation queue, by default; or approved or spam), newest first, with the page each is on and how many have each status. Use it before comments_moderate.",
        input: r#"{"type":"object","properties":{"status":{"type":"string","enum":["pending","approved","spam"]},"limit":{"type":"integer","minimum":1,"maximum":100},"offset":{"type":"integer","minimum":0}}}"#,
        effect: Effect::Read,
        permission: Some(MODERATE),
        run: list,
    },
    Tool {
        name: "comments_moderate",
        title: "Moderate a comment",
        description: "Approves a comment (it appears on the page), marks it as spam, or holds it for moderation again (status pending). Every change is recorded in the audit log.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"},"status":{"type":"string","enum":["approved","spam","pending"],"description":"approved shows it, spam hides it as spam, pending holds it."}},"required":["id","status"]}"#,
        effect: Effect::Write,
        permission: Some(MODERATE),
        run: moderate_one,
    },
];

#[derive(Deserialize)]
struct Filters {
    status: Option<String>,
    limit: Option<u64>,
    offset: Option<u64>,
}

#[derive(Deserialize)]
struct Moderation {
    id: u64,
    status: String,
}

fn status(value: &str) -> laravel::Result<Status> {
    Status::parse(value).ok_or_else(|| laravel::abort_with(422, "The status must be approved, spam or pending."))
}

fn list(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: Filters = args(input)?;
        let status = match filters.status.as_deref() {
            Some(value) => status(value)?,
            None => Status::Pending,
        };
        let comments: Vec<Comment> = on_site()
            .filter(Comment::status.eq(status.as_str()))
            .order_by(Comment::id.desc())
            .offset(filters.offset.unwrap_or(0))
            .limit(limit(filters.limit))
            .get()
            .await?;
        let pages = Page::find_many(comments.iter().map(|comment| comment.page_id).collect::<Vec<_>>()).await?;
        let parents = parents_of(&comments).await?;
        let items: Vec<_> = comments
            .into_iter()
            .map(|comment| row(comment, &pages, &parents))
            .collect();

        Ok(json!({ "status": status.as_str(), "counts": counts().await?, "items": items }))
    })
}

fn moderate_one(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let moderation: Moderation = args(input)?;
        let status = status(&moderation.status)?;
        let mut comment = here(moderation.id).await?;
        moderate(user, &mut comment, status).await?;

        Ok(json!({ "id": comment.id, "status": comment.status, "approved_at": comment.approved_at }))
    })
}
