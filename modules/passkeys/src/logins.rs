//! Signing in with a passkey. A passkey is already two factors (the device, and the fingerprint,
//! face or PIN that unlocks it; user verification is required), so it skips the authenticator-app
//! challenge.

use laravel::auth::Auth;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::webauthn as passkeys;
use cms_kernel::emit;
use cms_kernel::events::{Login as LoggedIn, LoginMethod};
use cms_kernel::http::handlers::dashboard;
use cms_kernel::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct PasskeyLogin {
    /// The browser's `PublicKeyCredential.toJSON()`, as a string.
    #[validate(required, max_length(65536))]
    credential: String,
}

pub async fn store(auth: Auth<User>, session: Session, Valid(input): Valid<PasskeyLogin>) -> laravel::Result<Redirect> {
    let (mut passkey, dynamic_state) = match passkeys::finish_sign_in(&session, &input.credential).await {
        Ok(found) => found,
        Err(error) => invalid!(credential => error.to_string()),
    };

    let user = User::find(passkey.user_id).await?;
    let Some(user) = user.filter(|user| !user.is_suspended()) else {
        invalid!(credential => "That passkey isn't registered here. It may have been removed.");
    };

    update!(passkey {
        dynamic_state,
        last_used_at: Some(laravel::now().timestamp()),
    })
    .await?;

    auth.login(&user).await?;
    // A passkey proves two factors at once, so it stands in for 2FA in this session (see
    // `User::owes_two_factor`).
    session.put(cms_kernel::models::PASSKEY_SESSION, user.id);
    emit!(LoggedIn {
        user_id: user.id,
        remember: false,
        method: LoginMethod::Passkey,
    });

    Ok(Redirect::intended(dashboard::show, ()))
}
