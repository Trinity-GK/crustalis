//! *Check now* on Admin → Accessibility: queues a check of the site's live pages.

use laravel::inertia;
use laravel::prelude::*;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;

use crate::checker::CheckPages;

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    CheckPages {
        site: sites::current_id(),
    }
    .dispatch()
    .await?;

    Entry::new("accessibility.checked", "Started an accessibility check")
        .by(user.id)
        .record()
        .await;

    inertia::flash("toast", "Checking every page. The list updates when it’s done.")?;
    Ok(Redirect::back())
}
