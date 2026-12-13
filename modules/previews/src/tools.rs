//! The assistant's way to share a draft, as the preview panel in the page form does.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::admin::page_previews::share;
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args};
use cms_module_pages::models::Page;

pub const TOOLS: &[Tool] = &[Tool {
    name: "preview_link_create",
    title: "Share a draft preview",
    description: "Makes a link anyone can open, without an account, to see a page's or post's current draft until it expires after 1, 7 or 30 days. Give the link to the person who should review it; it can't be shown again, only revoked in the page form.",
    input: r#"{"type":"object","properties":{"id":{"type":"integer","description":"The page or post."},"days":{"type":"integer","enum":[1,7,30]}},"required":["id","days"]}"#,
    effect: Effect::Write,
    permission: None,
    run: create,
}];

#[derive(Deserialize)]
struct NewPreview {
    id: u64,
    days: i64,
}

fn create(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let NewPreview { id, days } = args(input)?;
        let page = Page::on_site().find(id).await?.ok_or_else(|| laravel::abort(404))?;
        let (preview, url) = share(user, &page, days).await?;

        Ok(json!({ "url": url, "page_id": page.id, "expires_at": preview.expires_at }))
    })
}
