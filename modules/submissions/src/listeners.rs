//! Keeps an entry's state in step with its item when staff publish or unpublish it in the content
//! editor rather than in Admin → Submissions.

use laravel::event::{Event, listener};
use laravel::model::{Updated, update};

use cms_module_pages::models::Page;

use crate::models::{State, Submission};

#[listener]
pub async fn submissions_item_updated(event: Event<Updated<Page>>) {
    let page = &event.model;
    let found = Submission::query()
        .filter(Submission::page_id.eq(page.id))
        .first()
        .await;
    let Ok(Some(mut submission)) = found else {
        return;
    };
    let state = match (page.is_published(), submission.state) {
        (true, State::Draft | State::Waiting | State::Returned) => State::Live,
        (false, State::Live) => State::Returned,
        _ => return,
    };
    if let Err(error) = update!(submission { state: state }).await {
        tracing::warn!(%error, submission = submission.id, "couldn't follow an entry's item");
    }
}
