use laravel::auth::Auth;
use laravel::config::Section;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::config::cms::Cms;
use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn create(cms: Section<Cms>) -> laravel::Result<Page> {
    laravel::abort_unless(cms.registration_enabled, 404)?;

    Ok(inertia::render("auth/Register", props! {}))
}

pub async fn store(cms: Section<Cms>, auth: Auth<User>, Valid(form): Valid<SignUp>) -> laravel::Result<Redirect> {
    laravel::abort_unless(cms.registration_enabled, 404)?;

    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    auth.login(&user).await?;

    Ok(redirect!(dashboard::show))
}
