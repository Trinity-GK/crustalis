//! Approving changes to a live page: a publisher puts them on the site.

use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::admin::pages;
use crate::models::{Conflict, Page as CmsPage, PageChange, PagePolicy, User};
use crate::support::audit::Entry;

pub async fn store(Authenticated(user): Authenticated<User>, change: PageChange) -> laravel::Result<Redirect> {
    let mut page = CmsPage::on_site().find_or_fail(change.page_id).await?;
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

    inertia::flash("toast", "Changes approved and published.")?;

    Ok(redirect!(pages::edit, &page))
}
