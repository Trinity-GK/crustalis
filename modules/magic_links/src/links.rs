//! "Email me a sign-in link": a password-free way in. The link holds a random token, kept only as
//! a hash in the shared cache for 15 minutes and usable once. Opening it shows a button rather than
//! signing in straight away, because mail scanners open links too. The answer is the same whether
//! or not the address has an account, and two-factor authentication still applies after the link.

use laravel::cache;
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::prelude::*;

use cms_kernel::models::User;
use cms_kernel::support::{fingerprint, honeypot, i18n};

use crate::logins;
use crate::mail::MagicLinkEmail;

pub const MINUTES: i64 = 15;

#[laravel::input]
#[validate(anyone)]
pub struct RequestLink {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    form_token: Option<String>,
}

pub async fn create() -> laravel::Result<Page> {
    laravel::abort_unless(crate::enabled(), 404)?;

    Ok(inertia::render(
        "auth/MagicLink",
        props! { "honeypot" => honeypot::issue()? },
    ))
}

pub async fn store(Valid(form): Valid<RequestLink>) -> laravel::Result<Redirect> {
    const SENT: &str = "If that email has an account, we've sent it a sign-in link.";

    laravel::abort_unless(crate::enabled(), 404)?;

    if !honeypot::passes(form.website.as_deref(), form.form_token.as_deref())
        || !honeypot::may_email("sign-in-link", &form.email).await?
    {
        return Ok(Redirect::back().with("status", SENT));
    }

    if let Some(user) = User::first_where(User::email.eq(&form.email)).await?
        && user.may_sign_in()
    {
        let token = laravel::str::random(48);
        // The address goes with the id: a link sent before the email changed signs no one in.
        cache::put(&key(&token), (user.id, user.email.clone()), MINUTES.minutes()).await?;

        let url = cms_kernel::support::sites::emailed(&route!(logins::show, token = &token)?).await?;
        let locale = user.locale.clone().unwrap_or_else(i18n::current);
        mail::to(&user).queue(MagicLinkEmail { url, locale }).await?;
    }

    Ok(Redirect::back().with("status", SENT))
}

/// The cache key for a token: its hash, so the cache never holds a usable link.
pub fn key(token: &str) -> String {
    format!("magic-link:{}", fingerprint::sha256(token))
}
