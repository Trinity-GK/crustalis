use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::emit;
use crate::events::PasswordConfirmed;
use crate::http::handlers::dashboard;
use crate::http::middleware::PASSWORD_CONFIRMED_AT;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    password: Password,
}

pub async fn create() -> Page {
    inertia::render("auth/ConfirmPassword", props! {})
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    session.put(PASSWORD_CONFIRMED_AT, laravel::now().timestamp().as_second());

    emit!(PasswordConfirmed { user_id: user.id });

    Ok(Redirect::intended(dashboard::show, ()))
}
