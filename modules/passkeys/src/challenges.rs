//! Starting to sign in with a passkey: a fresh challenge for the browser to sign.
//! `passkey_logins::store` finishes it.

use laravel::prelude::*;

use crate::webauthn as passkeys;

pub async fn store(session: Session) -> laravel::Result<Json<serde_json::Value>> {
    laravel::abort_unless(passkeys::available(), 404)?;

    Ok(Json(passkeys::start_sign_in(&session)?))
}
