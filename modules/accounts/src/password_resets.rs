use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::breached_passwords::NotBreached;
use cms_kernel::emit;
use cms_kernel::events::PasswordReset;
use cms_kernel::http::handlers::sessions;
use cms_kernel::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed, NotBreached)]
    password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::auth::page(reset_password)]
pub async fn create(Params(token): Params<String>, Query(ResetLink { email }): Query<ResetLink>) -> Page {
    inertia::render("auth/ResetPassword", props! { "token" => token, "email" => email })
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    let unconfirmed = User::first_where(User::email.eq(&form.email))
        .await?
        .is_some_and(|user| user.email_verified_at.is_none());
    let mut user = passwords.reset(&form.email, &form.token, &form.password).await?;
    // The link reached the address, so its owner may be taking back an account someone else made.
    if unconfirmed {
        user.reclaim().await?;
        update!(user {
            password: &form.password
        })
        .await?;
    }

    emit!(cms_kernel::events::PasswordChanged { user_id: user.id });
    emit!(cms_kernel::events::SignedOutElsewhere { user_id: user.id });
    emit!(PasswordReset { user_id: user.id });

    Ok(redirect!(sessions::create).with("status", "Your password has been reset. You can log in now."))
}
