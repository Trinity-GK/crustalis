//! The AI assistant's tools for content: pages, posts and entries with their translations,
//! revisions, approvals and trash; tags; the content model; and globals.

use std::sync::LazyLock;

use cms_kernel::models::User;
use cms_kernel::tools::Tool;
use serde_json::Value;

mod content;
mod content_model;
mod editorial;
mod globals;
mod tags;

pub use content::{edit, summary};
pub use editorial::translate_item;

pub static TOOLS: LazyLock<Vec<Tool>> = LazyLock::new(|| {
    [
        content::TOOLS,
        content_model::TOOLS,
        editorial::TOOLS,
        globals::TOOLS,
        tags::TOOLS,
    ]
    .concat()
});

/// Runs this module's tool `name` for `user`. The API serves the same operations, so it gets the
/// same checks, approvals and audit entries.
pub async fn run(name: &str, user: &User, input: Value) -> laravel::Result<Value> {
    let tool = TOOLS
        .iter()
        .find(|tool| tool.name == name)
        .ok_or_else(|| laravel::Error::msg(format!("The pages module has no tool \"{name}\".")))?;
    (tool.run)(user, input).await
}
