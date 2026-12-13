//! Admin → PDF templates: the templates the modules ship, each changed by staff in Typst and kept
//! as versions, with a preview drawn from sample data.

pub mod previews;
pub mod restorations;
pub mod samples;
pub mod templates;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

use crate::templates::{Starter, Template};

/// The starter a `{template}` address names.
fn starter(key: &str) -> laravel::Result<&'static Starter> {
    crate::templates::starter(key).ok_or_else(|| laravel::abort(404))
}

/// The site's row for `starter`, made on its first save.
async fn saved(starter: &Starter) -> laravel::Result<Template> {
    if let Some(template) = Template::of(starter.key).await? {
        return Ok(template);
    }
    laravel::model::create!(Template { key: starter.key }).await
}

async fn record(user: &User, event: &'static str, description: String, template: &Template) {
    Entry::new(event, description)
        .by(user.id)
        .on("pdf_template", template.id)
        .record()
        .await;
}
