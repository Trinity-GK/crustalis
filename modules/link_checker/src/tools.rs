//! The assistant's view of Admin → Broken links.

use serde_json::{Value, json};

use crate::admin::links::reports;
use crate::models::Link;
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture};

pub const TOOLS: &[Tool] = &[Tool {
    name: "broken_links_list",
    title: "List broken links",
    description: "Lists links in published pages that were broken (or that redirect elsewhere) when last checked, with the status code or reason and the pages containing each, so they can be fixed with content_update. The check runs daily.",
    input: r#"{"type":"object","properties":{}}"#,
    effect: Effect::Read,
    permission: Some(cms_module_pages::permissions::PAGES_VIEW),
    run: list,
}];

fn list(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        Ok(json!({
            "links": reports().await?,
            "checked": Link::on_site().count().await?,
            "last_checked": Link::on_site().max::<laravel::time::Timestamp>("checked_at").await?,
        }))
    })
}
