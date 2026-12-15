use laravel::auth::Passwords;
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::prelude::*;

use crate::mail::ResetPasswordEmail;
use crate::password_resets;
use cms_kernel::emit;
use cms_kernel::events::PasswordResetLinkSent;
use cms_kernel::models::User;
use cms_kernel::support::{honeypot, i18n, sites};

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    form_token: Option<String>,
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "auth/ForgotPassword",
        props! { "honeypot" => honeypot::issue()? },
    ))
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ForgotPassword>) -> laravel::Result<Redirect> {
    const SENT: &str = "If that email has an account, we've sent it a reset link.";

    // Bots get the same answer as people, so the trap reveals nothing...
    if !honeypot::passes(form.website.as_deref(), form.form_token.as_deref())
        || !honeypot::may_email("password-reset", &form.email).await?
    {
        return Ok(Redirect::back().with("status", SENT));
    }

    // Written in the user's saved language, else the language of the page they asked from...
    passwords
        .send_reset_link_with(&form.email, async |user, token| {
            let url = sites::emailed(&route!(password_resets::create, token = &token, email = &form.email)?).await?;
            let locale = user.locale.clone().unwrap_or_else(i18n::current);

            mail::to(&user).queue(ResetPasswordEmail { url, token, locale }).await
        })
        .await?;

    emit!(PasswordResetLinkSent {
        email: form.email.clone()
    });

    Ok(Redirect::back().with("status", "If that email has an account, we've sent it a reset link."))
}
