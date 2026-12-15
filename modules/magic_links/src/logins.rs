//! Using a sign-in link (see `links`): opening it shows a button, and pressing the button
//! spends the link and signs in.

use laravel::auth::Auth;
use laravel::cache;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use cms_kernel::emit;
use cms_kernel::events::{Login as LoggedIn, LoginMethod};
use cms_kernel::http::handlers::dashboard;
use cms_kernel::http::handlers::two_factor_challenges::{self, PendingLogin};
use cms_kernel::models::User;
use cms_kernel::support::one_time;

use crate::links::{MINUTES, key};

const EXPIRED: &str = "That sign-in link has expired or was already used. Ask for a new one.";

pub async fn show(Params(token): Params<String>) -> laravel::Result<Response> {
    laravel::abort_unless(crate::enabled(), 404)?;

    let sent_to: Option<(u64, String)> = cache::get(&key(&token)).await?;
    if sent_to.is_none() {
        return Ok(Redirect::to("/login/link").with("status", EXPIRED).into_response());
    }

    Ok(inertia::render("auth/MagicLinkLogin", props! { "token" => token }).into_response())
}

pub async fn store(auth: Auth<User>, session: Session, Params(token): Params<String>) -> laravel::Result<Redirect> {
    laravel::abort_unless(crate::enabled(), 404)?;

    let sent_to: Option<(u64, String)> = one_time::take(&key(&token), MINUTES * 60).await?;
    let user = match sent_to {
        Some((id, email)) => User::find(id).await?.filter(|user| user.email == email),
        None => None,
    };
    let Some(mut user) = user.filter(User::may_sign_in) else {
        return Ok(Redirect::to("/login/link").with("status", EXPIRED));
    };
    // The link reached the address, so its owner may be taking back an account someone else made
    // with it: as with a reset link, whatever that person set up goes.
    if user.email_verified_at.is_none() {
        user.reclaim().await?;
    }

    if user.has_two_factor() {
        PendingLogin::start(&session, &user, false)?;
        return Ok(redirect!(two_factor_challenges::create));
    }

    auth.login(&user).await?;
    emit!(LoggedIn {
        user_id: user.id,
        remember: false,
        method: LoginMethod::MagicLink,
    });

    Ok(Redirect::intended(dashboard::show, ()))
}
