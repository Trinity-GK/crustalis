//! The "Your data" settings page: download everything (see `account_exports`) or delete the
//! account for good (GDPR article 17). Deleting needs the current password; pages the person wrote
//! stay, without an author, and the audit log keeps its entries without naming them.

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::emit;
use crate::events::Logout;
use crate::models::role::SUPER_ROLE;
use crate::models::{ContactMessage, User};
use crate::support::audit::Entry;

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteAccount {
    #[validate(required, current_password)]
    password: Password,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render("settings/Account", props! { "email" => user.email })
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    auth: Auth<User>,
    inertia: Inertia,
    Valid(_input): Valid<DeleteAccount>,
) -> laravel::Result<Redirect> {
    if user.is_admin() && User::query().filter(User::role.eq(SUPER_ROLE)).count().await? <= 1 {
        invalid!(password => "You're the only admin. Make someone else an admin before deleting your account.");
    }

    let (id, email) = (user.id, user.email.clone());

    auth.logout().await?;
    emit!(Logout { user_id: id });

    ContactMessage::query()
        .filter(ContactMessage::email.eq(&email))
        .delete()
        .await?;
    crate::modules::forget(&user).await?;
    user.delete().await?;

    Entry::new("user.self_deleted", "Deleted their own account")
        .on("user", id)
        .record()
        .await;

    inertia.clear_history();

    Ok(Redirect::to("/").with("status", "Your account and its data have been deleted."))
}
