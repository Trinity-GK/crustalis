//! *Check now* on the broken-links screen: queues a full link check.

use laravel::inertia;
use laravel::prelude::*;

use crate::models::User;
use crate::support::audit::Entry;
use crate::support::link_checker::CheckLinks;

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    CheckLinks.dispatch().await?;

    Entry::new("links.checked", "Started a link check")
        .by(user.id)
        .record()
        .await;

    inertia::flash("toast", "Checking links. Results appear here as they come in.")?;

    Ok(Redirect::back())
}
