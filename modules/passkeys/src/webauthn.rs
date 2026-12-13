//! Passkeys (WebAuthn): the browser's own sign-in with a key pair kept on a phone, laptop or
//! security key. The private key never leaves the device and only works on this site's domain, so a
//! passkey can't be phished, guessed or leaked from our database.
//!
//! The relying party is this service's `APP_URL`: its host is the RP ID and its origin the only one
//! accepted. Passkeys are deliberately not taken from the request's `Host` header, which a
//! phishing proxy could set to its own domain. Each ceremony's state lives in the session for the
//! five minutes the browser is given.

use std::borrow::Cow;

use laravel::prelude::*;
use webauthn_rp::bin::{Decode, Encode};
use webauthn_rp::request::auth::{AuthenticationVerificationOptions, DiscoverableCredentialRequestOptions};
use webauthn_rp::request::register::{CredProtect, PublicKeyCredentialUserEntity, UserHandle64};
use webauthn_rp::request::{AsciiDomain, PublicKeyCredentialDescriptor, RpId};
use webauthn_rp::response::auth::ser_relaxed::DiscoverableAuthenticationRelaxed64;
use webauthn_rp::response::register::ser_relaxed::RegistrationRelaxed;
use webauthn_rp::response::register::{CompressedPubKey, DynamicState, StaticState};
use webauthn_rp::response::{AuthTransports, CredentialId, Origin};
use webauthn_rp::{
    AuthenticatedCredential, DiscoverableAuthenticationServerState, PublicKeyCredentialCreationOptions,
    RegistrationServerState,
};

use crate::models::Passkey;
use cms_kernel::models::User;

const REGISTRATION: &str = "passkey_registration";
const SIGN_IN: &str = "passkey_sign_in";

pub const MAX_PASSKEYS: u64 = 10;

#[derive(Debug, thiserror::Error)]
pub enum PasskeyError {
    #[error("That passkey request expired. Try again.")]
    NoCeremony,
    #[error("Your browser's answer couldn't be verified. Try again.")]
    Rejected,
    #[error("That passkey isn't registered here. It may have been removed.")]
    Unknown,
    #[error("Passkeys need APP_URL to be a domain name, like localhost or example.com.")]
    Misconfigured,
}

struct RelyingParty {
    id: RpId,
    origin: String,
}

fn relying_party() -> Result<RelyingParty, PasskeyError> {
    let url = url::Url::parse(&laravel::config().app.url.to_string()).map_err(|_| PasskeyError::Misconfigured)?;
    // Browsers refuse IP addresses as relying parties, so `http://127.0.0.1` can't use passkeys.
    let Some(url::Host::Domain(host)) = url.host() else {
        return Err(PasskeyError::Misconfigured);
    };
    let domain = AsciiDomain::try_from(host.to_owned()).map_err(|_| PasskeyError::Misconfigured)?;

    Ok(RelyingParty {
        id: RpId::Domain(domain),
        origin: url.origin().ascii_serialization(),
    })
}

/// Whether this service can offer passkeys: its `APP_URL` must be a domain name.
pub fn available() -> bool {
    relying_party().is_ok()
}

/// Starts adding a passkey to `user`'s account. Returns the options for
/// `PublicKeyCredential.parseCreationOptionsFromJSON`.
pub async fn start_registration(session: &Session, user: &User) -> laravel::Result<serde_json::Value> {
    let rp = relying_party()?;
    let existing = Passkey::query().filter(Passkey::user_id.eq(user.id)).get().await?;

    // One handle per account, so a device replaces its old passkey for us instead of keeping two.
    let handle = existing
        .first()
        .and_then(|passkey| user_handle(&passkey.user_handle))
        .unwrap_or_else(UserHandle64::new);
    let exclude = existing
        .iter()
        .filter_map(|passkey| {
            let id = CredentialId::<Vec<u8>>::decode(hex::decode(&passkey.credential_id).ok()?).ok()?;
            Some(PublicKeyCredentialDescriptor {
                id,
                transports: AuthTransports::decode(0).ok()?,
            })
        })
        .collect();

    let fallback_name = format!("user-{}", user.id);
    let entity = PublicKeyCredentialUserEntity {
        name: user
            .email
            .as_str()
            .try_into()
            .or_else(|_| fallback_name.as_str().try_into())
            .map_err(|_| PasskeyError::Misconfigured)?,
        id: &handle,
        display_name: user.name.as_str().try_into().ok(),
    };

    let mut options = PublicKeyCredentialCreationOptions::passkey(&rp.id, entity, exclude);
    // Many authenticators (Google Password Manager, Chrome's virtual one) lack the credProtect
    // extension and refuse to create a passkey when it's enforced. Every sign-in requires user
    // verification anyway.
    options.extensions.cred_protect = CredProtect::None;
    let (server, client) = options.start_ceremony().map_err(|_| PasskeyError::Misconfigured)?;

    session.put(
        REGISTRATION,
        hex::encode(server.encode().map_err(|_| PasskeyError::Misconfigured)?),
    );

    Ok(serde_json::to_value(&client)?)
}

/// What a verified new passkey is stored as.
pub struct NewPasskey {
    pub credential_id: String,
    pub user_handle: String,
    pub static_state: String,
    pub dynamic_state: String,
}

/// Checks the browser's answer to [`start_registration`]. The ceremony can be finished once.
pub fn finish_registration(session: &Session, response: &str) -> Result<NewPasskey, PasskeyError> {
    let rp = relying_party()?;
    let state: String = session.pull(REGISTRATION).ok_or(PasskeyError::NoCeremony)?;
    let server = hex::decode(state)
        .ok()
        .and_then(|bytes| RegistrationServerState::<64>::decode(bytes.as_slice()).ok())
        .ok_or(PasskeyError::NoCeremony)?;

    let registration = serde_json::from_str::<RegistrationRelaxed>(response)
        .map(|relaxed| relaxed.0)
        .map_err(|error| {
            tracing::warn!(%error, "passkey registration unreadable");
            PasskeyError::Rejected
        })?;
    let origins = [Origin(Cow::Owned(rp.origin))];
    let options = webauthn_rp::request::register::RegistrationVerificationOptions::<Origin<'_>, Origin<'_>> {
        allowed_origins: &origins,
        ..Default::default()
    };
    let credential = server.verify(&rp.id, &registration, &options).map_err(|error| {
        tracing::warn!(%error, "passkey registration rejected");
        PasskeyError::Rejected
    })?;

    let (id, _, handle, static_state, dynamic_state, _) = credential.into_parts();

    Ok(NewPasskey {
        credential_id: hex::encode(id.as_ref()),
        user_handle: hex::encode(handle.encode().unwrap_or_else(|never| match never {})),
        static_state: hex::encode(static_state.encode().unwrap_or_else(|never| match never {})),
        dynamic_state: hex::encode(dynamic_state.encode().unwrap_or_else(|never| match never {})),
    })
}

/// Starts signing in with a passkey. The browser lets the person pick one of theirs for this site.
pub fn start_sign_in(session: &Session) -> laravel::Result<serde_json::Value> {
    let rp = relying_party()?;
    let (server, client) = DiscoverableCredentialRequestOptions::passkey(&rp.id)
        .start_ceremony()
        .map_err(|_| PasskeyError::Misconfigured)?;

    session.put(
        SIGN_IN,
        hex::encode(server.encode().map_err(|_| PasskeyError::Misconfigured)?),
    );

    Ok(serde_json::to_value(&client)?)
}

/// Checks the browser's answer to [`start_sign_in`]. Returns the passkey that signed it and its new
/// dynamic state (signature counter and backup flags), to be saved.
pub async fn finish_sign_in(session: &Session, response: &str) -> Result<(Passkey, String), PasskeyError> {
    let rp = relying_party()?;
    let state: String = session.pull(SIGN_IN).ok_or(PasskeyError::NoCeremony)?;
    let server = hex::decode(state)
        .ok()
        .and_then(|bytes| DiscoverableAuthenticationServerState::decode(bytes.as_slice()).ok())
        .ok_or(PasskeyError::NoCeremony)?;

    let authentication = serde_json::from_str::<DiscoverableAuthenticationRelaxed64>(response)
        .map(|relaxed| relaxed.0)
        .map_err(|error| {
            tracing::warn!(%error, "passkey sign-in unreadable");
            PasskeyError::Rejected
        })?;

    let credential_id = hex::encode(authentication.raw_id().as_ref());
    let passkey = Passkey::query()
        .filter(Passkey::credential_id.eq(&credential_id))
        .first()
        .await
        .ok()
        .flatten()
        .ok_or(PasskeyError::Unknown)?;

    let handle = user_handle(&passkey.user_handle).ok_or(PasskeyError::Unknown)?;
    if &handle != authentication.response().user_handle() {
        return Err(PasskeyError::Unknown);
    }

    let id_bytes = hex::decode(&passkey.credential_id).map_err(|_| PasskeyError::Unknown)?;
    let id = CredentialId::<&[u8]>::decode(id_bytes.as_slice()).map_err(|_| PasskeyError::Unknown)?;
    let static_bytes = hex::decode(&passkey.static_state).map_err(|_| PasskeyError::Unknown)?;
    let static_state =
        StaticState::<CompressedPubKey<[u8; 32], [u8; 32], [u8; 48], Vec<u8>>>::decode(static_bytes.as_slice())
            .map_err(|_| PasskeyError::Unknown)?;
    let dynamic_state = hex::decode(&passkey.dynamic_state)
        .ok()
        .and_then(|bytes| <[u8; 7]>::try_from(bytes).ok())
        .and_then(|bytes| DynamicState::decode(bytes).ok())
        .ok_or(PasskeyError::Unknown)?;

    let mut credential =
        AuthenticatedCredential::new(id, &handle, static_state, dynamic_state).map_err(|_| PasskeyError::Unknown)?;

    let origins = [Origin(Cow::Owned(rp.origin))];
    let options = AuthenticationVerificationOptions::<Origin<'_>, Origin<'_>> {
        allowed_origins: &origins,
        ..Default::default()
    };
    server
        .verify(&rp.id, &authentication, &mut credential, &options)
        .map_err(|error| {
            tracing::warn!(%error, "passkey sign-in rejected");
            PasskeyError::Rejected
        })?;

    let dynamic_state = hex::encode(
        credential
            .dynamic_state()
            .encode()
            .unwrap_or_else(|never| match never {}),
    );

    Ok((passkey, dynamic_state))
}

fn user_handle(hex_handle: &str) -> Option<UserHandle64> {
    let bytes = <[u8; 64]>::try_from(hex::decode(hex_handle).ok()?).ok()?;
    UserHandle64::decode(bytes).ok()
}
