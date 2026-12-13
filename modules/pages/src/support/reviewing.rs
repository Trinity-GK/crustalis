//! Changes waiting for approval: a publisher approves (puts them live) or rejects them, and their
//! author can withdraw them. The admin screens and the AI tools both come through here.

use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{Conflict, Page, PageChange, PagePolicy};
use cms_kernel::models::User;
use cms_kernel::notices::{self, Audience, Notice};
use cms_kernel::support::audit::Entry;

/// Puts `change` live as `user`, who must be allowed to publish. Returns its page as it is now.
pub async fn approve(user: &User, change: PageChange) -> laravel::Result<Page> {
    let mut page = Page::on_site().find_or_fail(change.page_id).await?;
    user.authorize(PagePolicy::update, &page).await?;
    laravel::abort_unless(user.can(PagePolicy::publish, ()).await?, 403)?;

    let locale = change.locale.clone();
    let author = change.user_id;

    if let Err(Conflict::SlugTaken) = change.apply(&mut page, user.id).await? {
        invalid!(slug => "The slug has already been taken.");
    }

    Entry::new("page.changes_approved", format!("Approved changes to “{}”", page.title))
        .by(user.id)
        .on("page", page.id)
        .with(json!({ "locale": locale, "author": author }))
        .record()
        .await;

    if let Some(author) = author {
        notices::send(
            Notice::new(
                notices::CHANGE_REVIEWED,
                Audience::User(author),
                "Your change to “:title” was approved and published",
            )
            .with("title", &page.title)
            .link(crate::listeners::edit_url(&page))
            .by(Some(user.id)),
        )
        .await;
    }

    Ok(page)
}

/// What became of changes turned down.
pub enum Dropped {
    /// Their author took them back.
    Withdrawn,
    /// A publisher rejected them.
    Rejected,
}

/// Drops `change` as `user`: its author withdraws it, or a publisher rejects it (and the author is
/// told). Returns its page.
pub async fn drop(user: &User, change: PageChange) -> laravel::Result<(Page, Dropped)> {
    let page = Page::on_site().find_or_fail(change.page_id).await?;
    user.authorize(PagePolicy::update, &page).await?;

    let is_author = change.user_id == Some(user.id);
    laravel::abort_unless(is_author || user.can(PagePolicy::publish, ()).await?, 403)?;

    PageChange::query()
        .filter(PageChange::id.eq(change.id))
        .delete()
        .await?;

    let (event, description, dropped) = match is_author {
        true => ("page.changes_withdrawn", "Withdrew changes to", Dropped::Withdrawn),
        false => ("page.changes_rejected", "Rejected changes to", Dropped::Rejected),
    };

    Entry::new(event, format!("{description} “{}”", page.title))
        .by(user.id)
        .on("page", page.id)
        .with(json!({ "locale": change.locale, "author": change.user_id }))
        .record()
        .await;

    if let (Dropped::Rejected, Some(author)) = (&dropped, change.user_id) {
        notices::send(
            Notice::new(
                notices::CHANGE_REVIEWED,
                Audience::User(author),
                "Your change to “:title” was turned down",
            )
            .with("title", &change.title)
            .link(crate::listeners::edit_url(&page))
            .by(Some(user.id)),
        )
        .await;
    }

    Ok((page, dropped))
}
