//! Approving changes to a live page: a publisher puts them on the site (`support::reviewing`).

use laravel::inertia;
use laravel::prelude::*;

use crate::admin::pages;
use crate::support::reviewing;
use cms_kernel::models::{PageChange, User};

pub async fn store(Authenticated(user): Authenticated<User>, change: PageChange) -> laravel::Result<Redirect> {
    let page = reviewing::approve(&user, change).await?;
    inertia::flash("toast", "Changes approved and published.")?;

    Ok(pages::editor(&page))
}
