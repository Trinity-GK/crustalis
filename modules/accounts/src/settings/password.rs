use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::breached_passwords::NotBreached;
use cms_kernel::emit;
use cms_kernel::events::PasswordUpdated;
use cms_kernel::models::User;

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
        emit!(cms_kernel::events::PasswordChanged { user_id });
        emit!(cms_kernel::events::SignedOutElsewhere { user_id });
        emit!(PasswordUpdated { user_id });
    }

    Ok(Redirect::back().with(
        "status",
        "Password updated. Your other devices have been signed out and your API tokens revoked.",
    ))
}
