//! Sending a notice from a module: declare its kind (`Module::notices`), then `notices::send` it.
//! Who gets it where is up to each reader's choices on Admin → Notifications: the bell, email,
//! chat and, with the web_push module, their browsers.

use laravel::inertia;
use laravel::prelude::*;

use cms_kernel::models::User;
use cms_kernel::notices::{self, Audience, Notice};

use crate::TEST_NOTICE;

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    notices::send(
        Notice::new(
            TEST_NOTICE,
            Audience::User(user.id),
            "A test notice for :name, from the examples",
        )
        .with("name", user.name.clone())
        .link("/admin/examples"),
    )
    .await;
    inertia::flash("toast", "Test notice sent.")?;

    Ok(Redirect::back())
}
