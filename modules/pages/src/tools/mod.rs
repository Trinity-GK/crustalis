//! The AI assistant's tools for content: pages, posts and entries with their translations,
//! revisions, approvals and trash; tags; the content model; and globals.

use std::sync::LazyLock;

use cms_kernel::tools::Tool;

mod content;
mod content_model;
mod editorial;
mod globals;
mod tags;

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
