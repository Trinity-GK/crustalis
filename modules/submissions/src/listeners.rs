//! Keeps an entry's state in step with its item when staff publish or unpublish it in the content
//! editor rather than in Admin → Submissions, and takes a suspended member's entries off the site.

use laravel::event::{Event, listener};
use laravel::model::{Updated, update};

use cms_kernel::models::User;
use cms_kernel::support::{content_cache, i18n, sites};
use cms_module_pages::models::{Page, PageStatus};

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

/// A suspended member's live entries leave the site with them, on every site (SUBMIT-7): they're
/// sent back, so the member can send them again for review if staff lift the suspension.
#[listener]
pub async fn submissions_member_suspended(event: Event<Updated<User>>) {
    let member = &event.model;
    if !member.is_suspended() {
        return;
    }
    // Every site's entries, not only the current one's: the account is the same everywhere.
    let here = sites::current_id();
    let taken = take_down_entries_of(member.id).await;
    sites::enter(here);
    if let Err(error) = taken {
        tracing::warn!(%error, member = member.id, "couldn't take a suspended member's entries down");
    }
}

async fn take_down_entries_of(member_id: u64) -> laravel::Result<()> {
    let live = Submission::query()
        .filter(Submission::user_id.eq(member_id))
        .filter(Submission::state.eq(State::Live))
        .get()
        .await?;
    if live.is_empty() {
        return Ok(());
    }
    for mut submission in live {
        sites::enter(submission.site_id);
        if let Some(mut item) = Page::on_site().find(submission.page_id).await? {
            update!(item {
                status: PageStatus::Draft,
                published_at: None::<laravel::time::Timestamp>,
            })
            .await?;
        }
        update!(submission {
            state: State::Returned,
            reason: Some(i18n::trans("Taken down: the account was suspended.")),
        })
        .await?;
    }
    content_cache::changed_on_every_site().await
}
