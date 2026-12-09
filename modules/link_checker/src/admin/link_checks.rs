//! *Check now* on the broken-links screen: queues a full link check.

use laravel::inertia;
use laravel::prelude::*;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

use crate::checker::CheckLinks;

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    CheckLinks.dispatch().await?;

    Entry::new("links.checked", "Started a link check")
        .by(user.id)
        .record()
        .await;

    inertia::flash("toast", "Checking links. Results appear here as they come in.")?;

    Ok(Redirect::back())
}
