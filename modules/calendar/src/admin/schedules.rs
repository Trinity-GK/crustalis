//! A scheduled page's or entry's publish time, moved from the calendar by dragging it to another day.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;
use cms_module_pages::models::{Page, PageRevision};
use cms_module_pages::support::content_types::{self, Action};

#[laravel::input]
#[validate(authenticated)]
pub struct NewTime {
    published_at: Timestamp,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut page: Page,
    Form(input): Form<NewTime>,
) -> laravel::Result<Redirect> {
    let kind = content_types::of(&page);
    if !kind.allows(&user, Action::Publish).await? {
        laravel::abort!(403);
    }
    if page.is_trashed() || !page.is_scheduled() {
        invalid!(published_at => "Only scheduled items can be moved.");
    }
    if input.published_at <= laravel::now().timestamp() {
        invalid!(published_at => "Choose a time in the future.");
    }

    PageRevision::snapshot(&page, Some(user.id)).await?;
    let was = page.published_at;
    update!(page {
        published_at: Some(input.published_at)
    })
    .await?;
    content_cache::changed().await?;

    Entry::new("page.rescheduled", format!("Rescheduled “{}”", page.title))
        .by(user.id)
        .on(kind.key, page.id)
        .with(json!({ "from": was, "to": input.published_at }))
        .record()
        .await;

    inertia::flash("toast", "Rescheduled.")?;

    Ok(Redirect::back())
}
