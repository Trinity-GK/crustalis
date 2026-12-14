use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::emit;
use crate::events::{Failed, Lockout, Login as LoggedIn, LoginMethod, Logout};
use crate::http::handlers::dashboard;
use crate::http::handlers::two_factor_challenges::{self, PendingLogin};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("auth/Login", props! {})
}

/// Wrong passwords allowed per account per hour from all addresses together, on top of the
/// per-address limit, so guesses spread over many IPs don't add up.
pub const ACCOUNT_LIMIT: Limit = Limit::per_hour(30);

pub async fn store(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let email = login.email.to_lowercase();
    let key = format!("login:{email}|{}", login.request().ip());
    let account_key = format!("login:{email}");

    // Each try is counted before the password is checked, so tries sent all at once can't slip
    // in under the limit; a right password clears the count.
    let checked = match rate_limit::attempt(&key, limit).await? {
        Ok(_) => rate_limit::attempt(&account_key, ACCOUNT_LIMIT).await?,
        locked => locked,
    };
    if let Err(error) = checked {
        emit!(Lockout {
            email: login.email.clone()
        });
        return Err(error.into());
    }

    let Some(user) = auth.validate(&login.email, &login.password).await? else {
        emit!(Failed {
            email: login.email.clone()
        });
        invalid!(email => "These credentials do not match our records.");
    };

    if user.is_suspended() {
        invalid!(email => "This account has been suspended.");
    }
    // A service account has no password anyone knows; say no more than for a wrong one.
    if user.service_account {
        invalid!(email => "These credentials do not match our records.");
    }

    rate_limit::clear(&key).await?;
    rate_limit::clear(&account_key).await?;

    if user.has_two_factor() {
        PendingLogin::start(login.request().session()?, &user, login.remember)?;

        return Ok(redirect!(two_factor_challenges::create));
    }

    auth.login(&user).remember(login.remember).await?;

    emit!(LoggedIn {
        user_id: user.id,
        remember: login.remember,
        method: LoginMethod::Password,
    });

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn destroy(auth: Auth<User>, session: Session, inertia: Inertia) -> laravel::Result<Redirect> {
    // Staff viewing the site as a customer: `logout` would sign the customer out on all their own
    // devices, so the impersonation ends instead.
    if crate::support::impersonation::stop(&auth, &session).await? {
        inertia.clear_history();
        return Ok(Redirect::to("/"));
    }

    let user_id = auth.id().await?;

    auth.logout().await?;

    if let Some(user_id) = user_id {
        emit!(Logout { user_id });
    }

    inertia.clear_history();

    Ok(Redirect::to("/"))
}
