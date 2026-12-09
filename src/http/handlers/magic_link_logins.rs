//! Using a sign-in link (see `magic_links`): opening it shows a button, and pressing the button
//! spends the link and signs in.

use laravel::auth::Auth;
use laravel::cache;
use laravel::config::Section;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::config::cms::Cms;
use crate::emit;
use crate::events::{Login as LoggedIn, LoginMethod};
use crate::http::handlers::dashboard;
use crate::http::handlers::magic_links::key;
use crate::http::handlers::two_factor_challenges::{self, PendingLogin};
use crate::models::User;

const EXPIRED: &str = "That sign-in link has expired or was already used. Ask for a new one.";

pub async fn show(cms: Section<Cms>, Params(token): Params<String>) -> laravel::Result<Response> {
    laravel::abort_unless(cms.magic_links_enabled, 404)?;

    let user_id: Option<u64> = cache::get(&key(&token)).await?;
    if user_id.is_none() {
        return Ok(Redirect::to("/login/link").with("status", EXPIRED).into_response());
    }

    Ok(inertia::render("auth/MagicLinkLogin", props! { "token" => token }).into_response())
}

pub async fn store(
    cms: Section<Cms>,
    auth: Auth<User>,
    session: Session,
    Params(token): Params<String>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(cms.magic_links_enabled, 404)?;

    let user_id: Option<u64> = cache::pull(&key(&token)).await?;
    let user = match user_id {
        Some(id) => User::find(id).await?,
        None => None,
    };
    let Some(mut user) = user.filter(|user| !user.is_suspended()) else {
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
