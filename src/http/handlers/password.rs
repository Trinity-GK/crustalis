use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::emit;
use crate::events::PasswordUpdated;
use crate::models::User;
use crate::support::breached_passwords::NotBreached;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed, NotBreached)]
    password: Password,
}

pub async fn edit() -> Page {
    inertia::render("settings/Password", props! {})
}

pub async fn update(auth: Auth<User>, Valid(form): Valid<UpdatePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;

    if let Some(user_id) = auth.id().await? {
        emit!(crate::events::PasswordChanged { user_id });
        emit!(crate::events::SignedOutElsewhere { user_id });
        emit!(PasswordUpdated { user_id });
    }

    Ok(Redirect::back().with(
        "status",
        "Password updated. Your other devices have been signed out and your API tokens revoked.",
    ))
}
