//! Confirming that an account's email address belongs to its owner: a signed link (60 minutes)
//! sent at sign-up and whenever the address changes. See `require_verified_email` for what waits
//! for it.

use laravel::auth::{EmailVerification, InvalidVerificationLink, MustVerifyEmail};
use laravel::inertia::{self, props};
use laravel::mail;
use laravel::prelude::*;
use laravel::url::InvalidSignature;

use crate::events::EmailVerified;
use crate::http::handlers::dashboard;
use crate::mail::VerifyEmailEmail;
use crate::models::User;
use crate::support::i18n;

/// "Check your inbox", with a button for a new link.
#[laravel::auth::page(verification_notice)]
pub async fn create(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(dashboard::show, ()).into_response();
    }

    inertia::render("auth/VerifyEmail", props! { "email" => &user.email }).into_response()
}

pub async fn store(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(dashboard::show, ()));
    }

    send_link(&user, &verification).await?;

    Ok(Redirect::back().with("status", "We've sent you a new link. Check your inbox."))
}

#[laravel::auth::page(verify_email)]
pub async fn show(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    let already = user.has_verified_email();
    if let Err(error) = verification.verify().await {
        if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() {
            return Ok(Redirect::to("/verify-email").with(
                "status",
                "That link has expired or is for another address. Ask for a new one below.",
            ));
        }

        return Err(error);
    }
    if !already {
        crate::emit!(EmailVerified { user_id: user.id });
    }

    Ok(Redirect::intended(dashboard::show, ()).with("status", "Your email address is confirmed."))
}

/// Emails `user` a confirmation link, in their language.
pub async fn send_link(user: &User, verification: &EmailVerification<User>) -> laravel::Result<()> {
    let url = verification.url(user)?;
    let locale = user.locale.clone().unwrap_or_else(i18n::current);

    mail::to(user).queue(VerifyEmailEmail { url, locale }).await
}
