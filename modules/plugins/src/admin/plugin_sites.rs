//! Whether a plugin is on for the current site (`plugins.manage`).

use laravel::inertia;
use laravel::prelude::*;

use cms_kernel::models::User;

use crate::models::Plugin;

#[laravel::input]
#[validate(authenticated)]
pub struct SiteInput {
    enabled: bool,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    plugin: Plugin,
    Valid(input): Valid<SiteInput>,
) -> laravel::Result<Redirect> {
    super::switch(&user, &plugin, input.enabled).await?;
    inertia::flash(
        "toast",
        if input.enabled {
            "Plugin switched on for this site."
        } else {
            "Plugin switched off for this site."
        },
    )?;

    Ok(Redirect::back())
}
