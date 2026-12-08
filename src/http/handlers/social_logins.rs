//! Signing in with Google, GitHub or Microsoft (`SOCIAL_PROVIDERS`). A returning person is found by
//! the provider's ID for them, never by email alone. An existing account is linked only through an
//! address the provider has verified; if that account's own address was never confirmed, its
//! password is replaced first, so whoever registered it with someone else's email can't keep a way
//! in. Two-factor authentication still applies, and new accounts follow `REGISTRATION_ENABLED`.

use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::config::Section;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::config::cms::Cms;
use crate::emit;
use crate::events::{Login as LoggedIn, LoginMethod, Registered};
use crate::http::handlers::dashboard;
use crate::http::handlers::two_factor_challenges::{self, PendingLogin};
use crate::models::{SocialAccount, User};
use crate::support::audit::Entry;
use crate::support::i18n;

/// Sends the visitor to the provider.
pub async fn create(cms: Section<Cms>, Params(provider): Params<Provider>) -> laravel::Result<Redirect> {
    laravel::abort_unless(enabled(&cms, &provider), 404)?;

    social::redirect(provider)
}

/// Where the provider sends them back.
pub async fn show(
    cms: Section<Cms>,
    auth: Auth<User>,
    session: Session,
    Params(provider): Params<Provider>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(enabled(&cms, &provider), 404)?;

    let profile = match social::user(provider).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return Ok(Redirect::to("/login")),
        Err(error) => return Err(error.into()),
    };

    let user = match find_or_create(&profile, cms.registration_enabled).await? {
        Found::User(user) => *user,
        Found::Unverified => {
            return Ok(Redirect::to("/login").with(
                "status",
                "That account didn't share a confirmed email address with us. Log in with your password instead.",
            ));
        }
        Found::NoRegistration => {
            return Ok(Redirect::to("/login").with("status", "There's no account for that email address."));
        }
    };

    if user.is_suspended() {
        return Ok(Redirect::to("/login").with("status", "This account has been suspended."));
    }

    if user.has_two_factor() {
        PendingLogin::start(&session, &user, true)?;
        return Ok(redirect!(two_factor_challenges::create));
    }

    auth.login(&user).remember(true).await?;
    emit!(LoggedIn {
        user_id: user.id,
        remember: true,
        method: LoginMethod::Social,
    });

    Ok(Redirect::intended(dashboard::show, ()))
}

/// The providers offered on the sign-in pages.
pub fn providers(cms: &Cms) -> Vec<String> {
    cms.social_providers
        .iter()
        .map(|name| name.trim().to_lowercase())
        .filter(|name| ["google", "github", "microsoft"].contains(&name.as_str()))
        .collect()
}

fn enabled(cms: &Cms, provider: &Provider) -> bool {
    providers(cms).iter().any(|name| provider == name.as_str())
}

enum Found {
    User(Box<User>),
    Unverified,
    NoRegistration,
}

async fn find_or_create(profile: &social::User, registration_enabled: bool) -> laravel::Result<Found> {
    let linked = SocialAccount::first_where(
        SocialAccount::provider.eq(&profile.provider) & SocialAccount::provider_id.eq(&profile.id),
    )
    .await?;
    if let Some(account) = linked
        && let Some(user) = User::find(account.user_id).await?
    {
        return Ok(Found::User(Box::new(user)));
    }

    let Some(email) = profile.verified_email().map(str::to_lowercase) else {
        return Ok(Found::Unverified);
    };

    let user = match User::first_where(User::email.eq(&email)).await? {
        Some(mut user) => {
            if user.email_verified_at.is_none() {
                let password = laravel::str::random(64);
                update!(user {
                    password: password.as_str(),
                    remember_token: None::<laravel::auth::RememberToken>,
                    email_verified_at: laravel::now(),
                })
                .await?;
            }
            user
        }
        None if !registration_enabled => return Ok(Found::NoRegistration),
        None => {
            // No password they know: they sign in with the provider, or set one by resetting it.
            let password = laravel::str::random(64);
            let user = create!(User {
                name: profile
                    .name
                    .as_deref()
                    .unwrap_or(&email)
                    .chars()
                    .take(255)
                    .collect::<String>(),
                email: &email,
                password: password.as_str(),
                email_verified_at: laravel::now(),
                locale: Some(i18n::current()),
            })
            .await?;
            emit!(Registered { user_id: user.id });
            user
        }
    };

    create!(SocialAccount {
        user_id: user.id,
        provider: &profile.provider,
        provider_id: &profile.id,
    })
    .await?;

    Entry::new(
        "auth.social_linked",
        format!("Linked their {} account", display_name(&profile.provider)),
    )
    .by(user.id)
    .on("user", user.id)
    .record()
    .await;

    Ok(Found::User(Box::new(user)))
}

fn display_name(provider: &Provider) -> &'static str {
    match provider.as_str() {
        "github" => "GitHub",
        "microsoft" => "Microsoft",
        _ => "Google",
    }
}
