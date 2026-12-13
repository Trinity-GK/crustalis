//! The passkeys on someone's account: listing them, adding one (after `registrations`
//! handed the browser its options), and removing one.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::Passkey;
use crate::webauthn::{self as passkeys, MAX_PASSKEYS};
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

#[laravel::input]
#[validate(authenticated)]
pub struct NewPasskey {
    #[validate(required, max_length(100))]
    name: String,
    /// The browser's `PublicKeyCredential.toJSON()`, as a string.
    #[validate(required, max_length(65536))]
    credential: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RenamedPasskey {
    #[validate(required, max_length(100))]
    name: String,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let list = Passkey::query()
        .filter(Passkey::user_id.eq(user.id))
        .order_by(Passkey::id.desc())
        .get()
        .await?;

    Ok(inertia::render(
        "settings/Passkeys",
        props! { "passkeys" => list, "available" => passkeys::available() },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<NewPasskey>,
) -> laravel::Result<Redirect> {
    if user.owes_passkey_sign_in().await? {
        invalid!(credential => cms_kernel::http::handlers::two_factor::PASSKEY_FIRST);
    }
    let count = Passkey::query().filter(Passkey::user_id.eq(user.id)).count().await?;
    if count >= MAX_PASSKEYS {
        invalid!(name => format!("You can have at most {MAX_PASSKEYS} passkeys. Remove one first."));
    }

    let verified = match passkeys::finish_registration(&session, &input.credential) {
        Ok(verified) => verified,
        Err(error) => invalid!(credential => error.to_string()),
    };

    if Passkey::query()
        .filter(Passkey::credential_id.eq(&verified.credential_id))
        .exists()
        .await?
    {
        invalid!(credential => "That passkey is already registered.");
    }

    let passkey = create!(Passkey {
        user_id: user.id,
        name: &input.name,
        credential_id: verified.credential_id,
        user_handle: verified.user_handle,
        static_state: verified.static_state,
        dynamic_state: verified.dynamic_state,
    })
    .await?;

    Entry::new("passkey.created", format!("Added passkey “{}”", passkey.name))
        .by(user.id)
        .on("passkey", passkey.id)
        .record()
        .await;

    Ok(Redirect::back().with("status", "Passkey added. You can now sign in with it."))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut passkey: Passkey,
    Valid(input): Valid<RenamedPasskey>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(passkey.user_id == user.id, 404)?;

    update!(passkey { name: &input.name }).await?;

    Ok(Redirect::back().with("status", "Passkey renamed."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, passkey: Passkey) -> laravel::Result<Redirect> {
    laravel::abort_unless(passkey.user_id == user.id, 404)?;

    let (id, name) = (passkey.id, passkey.name.clone());
    passkey.delete().await?;

    Entry::new("passkey.removed", format!("Removed passkey “{name}”"))
        .by(user.id)
        .on("passkey", id)
        .record()
        .await;

    Ok(Redirect::back().with("status", "Passkey removed."))
}
