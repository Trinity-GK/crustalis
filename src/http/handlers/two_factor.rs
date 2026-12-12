use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::emit;
use crate::events::TwoFactorDisabled;
use crate::models::User;
use crate::support::two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    current_password: Password,
}

/// The 2FA settings page. While setup is pending it shows the QR code and setup key; the
/// secret is never sent once 2FA is confirmed...
pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let setup = match (&user.two_factor_secret, user.two_factor_confirmed_at) {
        (Some(secret), None) => Some(json!({
            "qrCode": two_factor::qr_code_data_uri(secret, &user.email)?,
            "setupKey": secret.as_str(),
        })),
        _ => None,
    };

    let recovery_codes: Option<Vec<String>> = session.pull("two_factor_recovery_codes");

    Ok(inertia::render(
        "settings/TwoFactor",
        props! {
            "enabled" => user.has_two_factor(),
            "setup" => setup,
            "recoveryCodes" => recovery_codes,
            "recoveryCodesLeft" => user.two_factor_recovery_codes.as_ref().map(|codes| codes.len()),
        },
    ))
}

/// Why staff who signed in with only the password can't add a second factor (`owes_passkey_sign_in`).
pub const PASSKEY_FIRST: &str = "Sign in with your passkey first: this session signed in with the password alone.";

/// Starts setup with a fresh secret. 2FA stays off until a code is confirmed.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    if user.has_two_factor() {
        return Ok(Redirect::back());
    }
    if user.owes_passkey_sign_in().await? {
        invalid!(current_password => PASSKEY_FIRST);
    }

    update!(user {
        two_factor_secret: two_factor::generate_secret(),
        two_factor_recovery_codes: None::<Vec<String>>,
        two_factor_confirmed_at: None::<Timestamp>,
        two_factor_last_step: None::<i64>,
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    disable(&mut user).await?;

    emit!(TwoFactorDisabled {
        user_id: user.id,
        by: None
    });

    Ok(Redirect::back().with("status", "Two-factor authentication is off."))
}

pub async fn disable(user: &mut User) -> laravel::Result<()> {
    update!(user {
        two_factor_secret: None::<String>,
        two_factor_recovery_codes: None::<Vec<String>>,
        two_factor_confirmed_at: None::<Timestamp>,
        two_factor_last_step: None::<i64>,
    })
    .await?;

    Ok(())
}
