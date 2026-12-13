//! Changes waiting for approval: a publisher can reject them, and their author can withdraw them
//! (`support::reviewing`).

use laravel::inertia;
use laravel::prelude::*;

use crate::admin::pages;
use cms_kernel::models::{PageChange, User};
use cms_kernel::support::reviewing::{self, Dropped};

pub async fn destroy(Authenticated(user): Authenticated<User>, change: PageChange) -> laravel::Result<Redirect> {
    let (page, dropped) = reviewing::drop(&user, change).await?;
    inertia::flash(
        "toast",
        match dropped {
            Dropped::Withdrawn => "Your changes were withdrawn.",
            Dropped::Rejected => "Changes rejected.",
        },
    )?;

    Ok(pages::editor(&page))
}
