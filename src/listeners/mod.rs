//! Every authentication event lands in the audit log, and account changes become notices. The pages
//! module listens to page writes (its `listeners.rs`).

use laravel::event::{Event, listener};
use serde_json::json;

use crate::events::{
    EmailVerified, Failed, Lockout, Login, LoginMethod, Logout, OtherDeviceLogout, PasswordChanged, PasswordConfirmed,
    PasswordReset, PasswordResetLinkSent, PasswordUpdated, Person, RecoveryCodeUsed, RecoveryCodesGenerated,
    Registered, SessionRevoked, TwoFactorChallengeFailed, TwoFactorDisabled, TwoFactorEnabled,
};
use crate::notices::{self, Audience, Notice};
use crate::support::audit::Entry;

#[listener]
pub async fn audit_registered(event: Event<Registered>) {
    Entry::new("auth.registered", "Created an account")
        .by(event.user_id)
        .on("user", event.user_id)
        .record()
        .await;
}

/// Plugins that hear `user.registered` and `user.verified` (with the `people` capability) get the
/// account as a person token.
#[listener]
pub async fn announce_registered(event: Event<Registered>) {
    announce_user("user.registered", event.user_id).await;
}

#[listener]
pub async fn announce_verified(event: Event<EmailVerified>) {
    announce_user("user.verified", event.user_id).await;
}

async fn announce_user(name: &'static str, id: u64) {
    let user = match crate::models::User::find(id).await {
        Ok(Some(user)) => user,
        Ok(None) => return,
        Err(error) => return laravel::report(error),
    };
    crate::events::announce(
        name,
        // No account id: plugins get the opaque `user` token instead (see `Announced`).
        json!({ "name": user.name, "locale": user.locale }),
        vec![("user", Person::User(user.id))],
    )
    .await;
}

#[listener]
pub async fn audit_login(event: Event<Login>) {
    let description = match event.method {
        LoginMethod::Password => "Signed in with a password",
        LoginMethod::TwoFactor => "Signed in with 2FA",
        LoginMethod::MagicLink => "Signed in with an email link",
        LoginMethod::Social => "Signed in with a linked account",
        LoginMethod::Passkey => "Signed in with a passkey",
    };

    Entry::new("auth.login", description)
        .by(event.user_id)
        .on("user", event.user_id)
        .with(json!({ "remember": event.remember, "method": event.method.as_str() }))
        .record()
        .await;
}

#[listener]
pub async fn audit_logout(event: Event<Logout>) {
    Entry::new("auth.logout", "Signed out").by(event.user_id).record().await;
}

#[listener]
pub async fn audit_failed(event: Event<Failed>) {
    Entry::new("auth.failed", "Failed sign-in attempt")
        .with(json!({ "email": event.email }))
        .record()
        .await;
}

#[listener]
pub async fn audit_lockout(event: Event<Lockout>) {
    Entry::new("auth.lockout", "Too many sign-in attempts")
        .with(json!({ "email": event.email }))
        .record()
        .await;
}

#[listener]
pub async fn audit_password_updated(event: Event<PasswordUpdated>) {
    Entry::new("auth.password_updated", "Changed their password")
        .by(event.user_id)
        .on("user", event.user_id)
        .record()
        .await;
}

#[listener]
pub async fn audit_password_reset_link_sent(event: Event<PasswordResetLinkSent>) {
    Entry::new("auth.password_reset_link", "Requested a password reset link")
        .with(json!({ "email": event.email }))
        .record()
        .await;
}

#[listener]
pub async fn audit_password_reset(event: Event<PasswordReset>) {
    Entry::new("auth.password_reset", "Reset their password with an email link")
        .by(event.user_id)
        .on("user", event.user_id)
        .record()
        .await;
}

#[listener]
pub async fn audit_password_confirmed(event: Event<PasswordConfirmed>) {
    Entry::new(
        "auth.password_confirmed",
        "Confirmed their password for a sensitive action",
    )
    .by(event.user_id)
    .record()
    .await;
}

#[listener]
pub async fn audit_other_device_logout(event: Event<OtherDeviceLogout>) {
    Entry::new("auth.other_devices_logout", "Signed out of all other devices")
        .by(event.user_id)
        .on("user", event.user_id)
        .record()
        .await;
}

#[listener]
pub async fn audit_session_revoked(event: Event<SessionRevoked>) {
    Entry::new("auth.session_revoked", "Signed out another device")
        .by(event.user_id)
        .on("user", event.user_id)
        .record()
        .await;
}

#[listener]
pub async fn audit_two_factor_enabled(event: Event<TwoFactorEnabled>) {
    Entry::new("auth.2fa_enabled", "Turned on two-factor authentication")
        .by(event.user_id)
        .on("user", event.user_id)
        .record()
        .await;
}

#[listener]
pub async fn audit_two_factor_disabled(event: Event<TwoFactorDisabled>) {
    let entry = match event.by {
        Some(admin) => Entry::new("auth.2fa_reset", "Reset another user's two-factor authentication").by(admin),
        None => Entry::new("auth.2fa_disabled", "Turned off two-factor authentication").by(event.user_id),
    };

    entry.on("user", event.user_id).record().await;
}

#[listener]
pub async fn audit_recovery_codes_generated(event: Event<RecoveryCodesGenerated>) {
    Entry::new("auth.recovery_codes", "Generated new recovery codes")
        .by(event.user_id)
        .on("user", event.user_id)
        .record()
        .await;
}

#[listener]
pub async fn audit_recovery_code_used(event: Event<RecoveryCodeUsed>) {
    Entry::new("auth.recovery_code_used", "Signed in with a recovery code")
        .by(event.user_id)
        .on("user", event.user_id)
        .with(json!({ "remaining": event.remaining }))
        .record()
        .await;
}

#[listener]
pub async fn audit_two_factor_challenge_failed(event: Event<TwoFactorChallengeFailed>) {
    Entry::new("auth.2fa_failed", "Entered a wrong two-factor code")
        .on("user", event.user_id)
        .record()
        .await;
}

#[listener]
pub async fn notice_password_changed(event: Event<PasswordChanged>) {
    notices::send(Notice::new(
        notices::PASSWORD_CHANGED,
        Audience::User(event.user_id),
        "Your password was changed. If this wasn't you, reset it now and sign out your other devices.",
    ))
    .await;
}

#[listener]
pub async fn notice_two_factor_disabled(event: Event<TwoFactorDisabled>) {
    let message = match event.by {
        Some(_) => {
            "An administrator turned off two-factor sign-in for your account. Set it up again in your security settings."
        }
        None => "Two-factor sign-in was turned off for your account. If this wasn't you, change your password now.",
    };

    notices::send(Notice::new(notices::TWO_FACTOR_DISABLED, Audience::User(event.user_id), message).by(event.by)).await;
}
