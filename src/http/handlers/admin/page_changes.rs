//! Changes waiting for approval: a publisher can reject them, and their author can withdraw them.

use laravel::inertia;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::admin::pages;
use crate::models::{Page as CmsPage, PageChange, PagePolicy, User};
use crate::support::audit::Entry;

pub async fn destroy(Authenticated(user): Authenticated<User>, change: PageChange) -> laravel::Result<Redirect> {
    let page = CmsPage::on_site().find_or_fail(change.page_id).await?;
    user.authorize(PagePolicy::update, &page).await?;

    let is_author = change.user_id == Some(user.id);
    laravel::abort_unless(is_author || user.can(PagePolicy::publish, ()).await?, 403)?;

    PageChange::query()
        .filter(PageChange::id.eq(change.id))
        .delete()
        .await?;

    let (event, description, toast) = match is_author {
        true => (
            "page.changes_withdrawn",
            "Withdrew changes to",
            "Your changes were withdrawn.",
        ),
        false => ("page.changes_rejected", "Rejected changes to", "Changes rejected."),
    };

    Entry::new(event, format!("{description} “{}”", page.title))
        .by(user.id)
        .on("page", page.id)
        .with(json!({ "locale": change.locale, "author": change.user_id }))
        .record()
        .await;

    inertia::flash("toast", toast)?;

    Ok(redirect!(pages::edit, &page))
}
