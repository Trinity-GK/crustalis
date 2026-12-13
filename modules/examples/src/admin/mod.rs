//! One small, working demo per feature, for staff (`EXAMPLES_ENABLED`). Each is meant to be read
//! next to its Vue page in `resources/js/admin/pages/admin/examples/` in this module and copied from.

pub mod chat;
pub mod clicks;
pub mod clock;
pub mod messages;
pub mod notices;
pub mod signups;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

pub async fn index() -> Page {
    inertia::render("admin/examples/Index", props! {})
}

/// The examples that need no data from the server: just their page.
pub async fn show(Params(example): Params<String>) -> laravel::Result<Page> {
    let component = match example.as_str() {
        "presence" => "admin/examples/Presence",
        "http" => "admin/examples/Http",
        "interface" => "admin/examples/Interface",
        "content" => "admin/examples/Content",
        "email" => "admin/examples/Email",
        _ => laravel::abort!(404),
    };

    Ok(inertia::render(component, props! {}))
}
