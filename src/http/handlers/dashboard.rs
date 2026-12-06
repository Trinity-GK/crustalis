use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::config::cms::AppRole;
use crate::models::User;

/// The signed-in home. On the admin service there is no customer dashboard, so it's the admin panel.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> Response {
    if AppRole::current() == AppRole::Admin {
        return Redirect::to("/admin").into_response();
    }

    inertia::render("Dashboard", props! { "name" => user.name }).into_response()
}
