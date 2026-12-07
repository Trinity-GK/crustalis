use laravel::inertia;
use laravel::prelude::*;

use crate::emit;
use crate::events::TwoFactorDisabled;
use crate::http::handlers::two_factor;
use crate::models::{User, UserPolicy};

/// Clears another user's 2FA, for example after a lost phone. They can log in with their password again.
pub async fn destroy(Authenticated(admin): Authenticated<User>, mut user: User) -> laravel::Result<Redirect> {
    admin.authorize(UserPolicy::reset_two_factor, &user).await?;

    two_factor::disable(&mut user).await?;

    emit!(TwoFactorDisabled {
        user_id: user.id,
        by: Some(admin.id)
    });

    inertia::flash("toast", "Two-factor authentication reset.")?;

    Ok(Redirect::back())
}
