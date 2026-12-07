use laravel::model::update;
use laravel::prelude::*;

use crate::emit;
use crate::events::RecoveryCodesGenerated;
use crate::http::handlers::two_factor::ConfirmPassword;
use crate::models::User;
use crate::support::two_factor;

/// Replaces every recovery code; the old ones stop working immediately.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    if !user.has_two_factor() {
        return Ok(Redirect::back());
    }

    let codes = two_factor::generate_recovery_codes();

    update!(user {
        two_factor_recovery_codes: codes.clone()
    })
    .await?;

    session.flash("two_factor_recovery_codes", codes);

    emit!(RecoveryCodesGenerated { user_id: user.id });

    Ok(Redirect::back().with("status", "New recovery codes generated. The old ones no longer work."))
}
