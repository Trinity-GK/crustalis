//! "Email me a sign-in link": a password-free way in. The link holds a random token, kept only as
//! a hash in the shared cache for 15 minutes and usable once. Opening it shows a button rather than
//! signing in straight away, because mail scanners open links too. The answer is the same whether
//! or not the address has an account, and two-factor authentication still applies after the link.

use laravel::cache;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::prelude::*;

use crate::config::cms::Cms;
use crate::http::handlers::magic_link_logins;
use crate::mail::MagicLinkEmail;
use crate::models::User;
use crate::support::{fingerprint, honeypot, i18n};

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

pub async fn create(cms: Section<Cms>) -> laravel::Result<Page> {
    laravel::abort_unless(cms.magic_links_enabled, 404)?;

    Ok(inertia::render(
        "auth/MagicLink",
        props! { "honeypot" => honeypot::issue()? },
    ))
}

pub async fn store(cms: Section<Cms>, Valid(form): Valid<RequestLink>) -> laravel::Result<Redirect> {
    const SENT: &str = "If that email has an account, we've sent it a sign-in link.";

    laravel::abort_unless(cms.magic_links_enabled, 404)?;

    if !honeypot::passes(form.website.as_deref(), form.form_token.as_deref()) {
        return Ok(Redirect::back().with("status", SENT));
    }

    if let Some(user) = User::first_where(User::email.eq(&form.email)).await?
        && !user.is_suspended()
    {
        let token = laravel::str::random(48);
        cache::put(&key(&token), user.id, MINUTES.minutes()).await?;

        let url = route!(magic_link_logins::show, token = &token)?;
        let locale = user.locale.clone().unwrap_or_else(i18n::current);
        mail::to(&user).queue(MagicLinkEmail { url, locale }).await?;
    }

    Ok(Redirect::back().with("status", SENT))
}

/// The cache key for a token: its hash, so the cache never holds a usable link.
pub fn key(token: &str) -> String {
    format!("magic-link:{}", fingerprint::sha256(token))
}
