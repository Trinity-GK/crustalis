//! Suspending a reported thing's author from Admin → Reports. Its own route, since suspending asks
//! for the password again (sudo mode) as it does under Admin → Users, while the other actions don't.

use laravel::inertia;
use laravel::prelude::*;

use crate::admin::{parse_key, resolve};
use crate::models::SUSPEND;
use cms_kernel::models::User;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(subject): Params<String>,
) -> laravel::Result<Redirect> {
    let (module, kind, id) = parse_key(&subject).ok_or_else(|| laravel::abort(404))?;
    let done = resolve(&user, &module, &kind, id, SUSPEND).await?;
    inertia::flash("toast", done)?;

    Ok(Redirect::back())
}
