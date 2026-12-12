use laravel::auth::RememberToken;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::emit;
use crate::events::TwoFactorEnabled;
use crate::http::handlers::two_factor_challenges::accept_code;
use crate::models::User;
use crate::support::two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmCode {
    #[validate(required, max_length(16))]
    code: String,
}

/// Turns 2FA on once the user proves their app produces valid codes, and shows the recovery codes once.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<ConfirmCode>,
) -> laravel::Result<Redirect> {
    if user.two_factor_secret.is_none() || user.two_factor_confirmed_at.is_some() {
        return Ok(Redirect::back());
    }

    if !accept_code(&user, &form.code).await? {
        invalid!(code => "That code didn't match. Check your phone's clock and try the newest code.");
    }

    let codes = two_factor::generate_recovery_codes();

    // Whoever was already signed in elsewhere (perhaps the reason for turning 2FA on) is signed
    // out: other sessions end and no "remember me" cookie works any more.
    update!(user {
        two_factor_recovery_codes: codes.clone(),
        two_factor_confirmed_at: laravel::now(),
        remember_token: None::<RememberToken>,
    })
    .await?;
    db::table("sessions")
        .filter(db::col("user_id").eq(user.id) & db::col("id").ne(session.id()))
        .delete()
        .await?;

    session.flash("two_factor_recovery_codes", codes);

    emit!(TwoFactorEnabled { user_id: user.id });
    emit!(crate::events::SignedOutElsewhere { user_id: user.id });

    Ok(Redirect::back().with("status", "Two-factor authentication is on."))
}
