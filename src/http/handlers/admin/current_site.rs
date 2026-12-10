//! The admin's site switcher: which site the admin panel reads and writes (docs/multi-site.md).

use laravel::prelude::*;

use crate::models::{Site, User};
use crate::support::sites::ADMIN_SITE;

#[laravel::input]
#[validate(authenticated)]
pub struct ChooseSite {
    site: u64,
}

/// Anyone switches to a site they work on (admins work on every site).
pub async fn update(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<ChooseSite>,
) -> laravel::Result<Redirect> {
    let site = Site::find_or_fail(input.site).await?;
    laravel::abort_unless(user.is_staff_on(site.id).await?, 403)?;

    session.put(ADMIN_SITE, site.id);

    Ok(Redirect::to("/admin"))
}
