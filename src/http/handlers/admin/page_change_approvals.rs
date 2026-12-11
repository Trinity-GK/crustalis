//! Approving changes to a live page: a publisher puts them on the site (`support::reviewing`).

use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::pages;
use crate::models::{PageChange, User};
use crate::support::reviewing;

pub async fn store(Authenticated(user): Authenticated<User>, change: PageChange) -> laravel::Result<Redirect> {
    let page = reviewing::approve(&user, change).await?;
    inertia::flash("toast", "Changes approved and published.")?;

    Ok(pages::editor(&page))
}
