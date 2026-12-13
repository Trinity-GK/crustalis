//! Starting to add a passkey: the options the browser needs to create one. `passkeys::store`
//! finishes it.

use laravel::prelude::*;

use crate::webauthn as passkeys;
use cms_kernel::models::User;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Json<serde_json::Value>> {
    laravel::abort_unless(passkeys::available(), 404)?;
    laravel::abort_if(user.owes_passkey_sign_in().await?, 403)?;

    Ok(Json(passkeys::start_registration(&session, &user).await?))
}
