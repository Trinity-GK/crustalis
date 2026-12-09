//! Every authentication event lands in the audit log; page writes refresh the public site's cache and
//! tell open admin screens (`ContentChanged`).

use laravel::event::{Event, listener};
use laravel::model::{Created, Deleted, Updated};
use serde_json::json;

use crate::events::{
    ContentChanged, Failed, Lockout, Login, LoginMethod, Logout, OtherDeviceLogout, PasswordConfirmed, PasswordReset,
    PasswordResetLinkSent, PasswordUpdated, RecoveryCodeUsed, RecoveryCodesGenerated, Registered, SessionRevoked,
    TwoFactorChallengeFailed, TwoFactorDisabled, TwoFactorEnabled,
};
use crate::models::{Page, PageChange, PageRedirect, PageTranslation};
use crate::support::audit::Entry;
use crate::support::{content_cache, page_paths, webhooks};

#[listener]
pub async fn audit_registered(event: Event<Registered>) {
    Entry::new("auth.registered", "Created an account")
        .by(event.user_id)
        .on("user", event.user_id)
        .record()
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

// --- Content changes ----------------------------------------------------------------------------

#[listener]
pub async fn page_created(_: Event<Created<Page>>) {
    content_changed().await;
}

#[listener]
pub async fn page_updated(_: Event<Updated<Page>>) {
    content_changed().await;
}

#[listener]
pub async fn page_deleted(_: Event<Deleted<Page>>) {
    content_changed().await;
}

// --- Webhooks ------------------------------------------------------------------------------------

#[listener]
pub async fn webhook_page_created(event: Event<Created<Page>>) {
    webhooks::page_changed("page.created", &event.model).await;
}

#[listener]
pub async fn webhook_page_updated(event: Event<Updated<Page>>) {
    webhooks::page_changed("page.updated", &event.model).await;
}

#[listener]
pub async fn webhook_page_deleted(event: Event<Deleted<Page>>) {
    webhooks::page_changed("page.deleted", &event.model).await;
}

#[listener]
pub async fn webhook_translation_created(event: Event<Created<PageTranslation>>) {
    translation_changed(event.model.page_id).await;
}

#[listener]
pub async fn webhook_translation_updated(event: Event<Updated<PageTranslation>>) {
    translation_changed(event.model.page_id).await;
}

#[listener]
pub async fn webhook_translation_deleted(event: Event<Deleted<PageTranslation>>) {
    translation_changed(event.model.page_id).await;
}

async fn translation_changed(page_id: u64) {
    if let Ok(Some(page)) = Page::on_site().find(page_id).await {
        webhooks::page_changed("page.updated", &page).await;
    }
}

#[listener]
pub async fn translation_created(_: Event<Created<PageTranslation>>) {
    content_changed().await;
}

#[listener]
pub async fn translation_updated(_: Event<Updated<PageTranslation>>) {
    content_changed().await;
}

#[listener]
pub async fn translation_deleted(_: Event<Deleted<PageTranslation>>) {
    content_changed().await;
}

#[listener]
pub async fn change_proposed(_: Event<Created<PageChange>>) {
    crate::emit!(ContentChanged {});
}

#[listener]
pub async fn change_resolved(_: Event<Deleted<PageChange>>) {
    crate::emit!(ContentChanged {});
}

// --- Nested addresses ----------------------------------------------------------------------------
//
// A page's path spells out its parents' slugs, so a new page, a new parent or a new slug anywhere
// above it changes it. Inside the write's transaction, like the redirects below.

#[listener(at_dispatch)]
pub async fn path_on_page_created(_: Event<Created<Page>>) -> laravel::Result<()> {
    page_paths::rebuild().await
}

#[listener(at_dispatch)]
pub async fn path_on_page_updated(event: Event<Updated<Page>>) -> laravel::Result<()> {
    if event.changes.has(Page::slug) || event.changes.has(Page::parent_id) {
        page_paths::rebuild().await?;
    }

    Ok(())
}

#[listener(at_dispatch)]
pub async fn path_on_page_deleted(_: Event<Deleted<Page>>) -> laravel::Result<()> {
    page_paths::rebuild().await
}

#[listener(at_dispatch)]
pub async fn path_on_translation_created(_: Event<Created<PageTranslation>>) -> laravel::Result<()> {
    page_paths::rebuild().await
}

#[listener(at_dispatch)]
pub async fn path_on_translation_updated(event: Event<Updated<PageTranslation>>) -> laravel::Result<()> {
    if event.changes.has(PageTranslation::slug) {
        page_paths::rebuild().await?;
    }

    Ok(())
}

#[listener(at_dispatch)]
pub async fn path_on_translation_deleted(_: Event<Deleted<PageTranslation>>) -> laravel::Result<()> {
    page_paths::rebuild().await
}

// --- Old addresses ------------------------------------------------------------------------------
//
// Whatever changed the slug (a save, an approval, restoring a revision), the old address keeps
// working. These run inside the write's transaction, so a rolled-back save leaves no redirect.

#[listener(at_dispatch)]
pub async fn remember_page_slug(event: Event<Updated<Page>>) -> laravel::Result<()> {
    if event.changes.has(Page::slug) {
        let old: &str = event.changes.old(Page::slug);
        PageRedirect::remember(event.model.id, "", old, &event.model.slug).await?;
    }

    Ok(())
}

#[listener(at_dispatch)]
pub async fn remember_translation_slug(event: Event<Updated<PageTranslation>>) -> laravel::Result<()> {
    if event.changes.has(PageTranslation::slug) {
        let old: &str = event.changes.old(PageTranslation::slug);
        let model = &event.model;
        PageRedirect::remember(model.page_id, &model.locale, old, &model.slug).await?;
    }

    Ok(())
}

async fn content_changed() {
    if let Err(error) = content_cache::changed().await {
        laravel::report(error);
    }

    crate::emit!(ContentChanged {});
}
