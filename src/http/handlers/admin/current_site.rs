//! The admin's site switcher: which site the admin panel reads and writes (docs/multi-site.md).

use laravel::prelude::*;

use crate::models::{Site, User};
use crate::support::sites::ADMIN_SITE;

#[laravel::input]
#[validate(authenticated)]
pub struct ChooseSite {
    site: u64,
}

/// Until each site has its own members and roles, only admins work on more than one site.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<ChooseSite>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.is_admin(), 403)?;
    let site = Site::find_or_fail(input.site).await?;

    session.put(ADMIN_SITE, site.id);

    Ok(Redirect::to("/admin"))
}
