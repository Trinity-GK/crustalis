use laravel::auth::EmailVerification;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::mail::{self, Address};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::config::cms::Cms;
use crate::http::handlers::email_verifications;
use crate::mail::EmailChangedEmail;
use crate::models::User;
use crate::support::i18n;

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    email: String,
    #[fill(skip)]
    #[validate(required, current_password)]
    current_password: Password,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let choices = crate::modules::account_choices(Some(&user)).await?;

    Ok(inertia::render("settings/Profile", props! { user, choices }))
}

/// A new email address has to be confirmed again, and the old one hears about the change.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    verification: EmailVerification<User>,
    Valid(input): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    let old_email = user.email.clone();
    let email_changed = input.email != old_email;

    match email_changed {
        true => {
            update!(user {
                email_verified_at: None::<Timestamp>,
                ..input
            })
            .await?
        }
        false => update!(user { ..input }).await?,
    }

    if !email_changed {
        return Ok(Redirect::back().with("status", "Profile updated."));
    }

    let locale = user.locale.clone().unwrap_or_else(i18n::current);
    mail::to(Address::new(&old_email))
        .queue(EmailChangedEmail {
            new_email: user.email.clone(),
            locale,
        })
        .await?;

    if !laravel::config().section::<Cms>().require_email_verification {
        return Ok(Redirect::back().with("status", "Profile updated."));
    }

    email_verifications::send_link(&user, &verification).await?;

    Ok(Redirect::back().with(
        "status",
        "Profile updated. We've sent a link to your new address to confirm it.",
    ))
}
