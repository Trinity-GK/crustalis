//! **Check now** on Admin → System: asks for the newest CMS release at once instead of waiting for
//! the daily `cms:check-updates` (src/support/updates.rs).

use laravel::inertia;
use laravel::prelude::*;

use cms_kernel::support::updates;

pub async fn store() -> laravel::Result<Redirect> {
    let status = updates::check().await?;
    let toast = match (&status.error, status.available) {
        (Some(_), _) => "Couldn't check for updates. Admin → System says why.",
        (None, true) => "A newer release is out.",
        (None, false) => "This site runs the newest release.",
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}
