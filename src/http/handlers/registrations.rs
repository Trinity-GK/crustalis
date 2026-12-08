use laravel::auth::{Auth, EmailVerification};
use laravel::config::Section;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::config::cms::Cms;
use crate::emit;
use crate::events::Registered;
use crate::http::handlers::{dashboard, email_verifications, social_logins};
use crate::models::User;
use crate::support::breached_passwords::NotBreached;
use crate::support::{honeypot, i18n, turnstile};

#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed, NotBreached)]
    password: Password,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    form_token: Option<String>,
    #[serde(default)]
    captcha: Option<String>,
}

pub async fn create(cms: Section<Cms>) -> laravel::Result<Page> {
    laravel::abort_unless(cms.registration_enabled, 404)?;

    Ok(inertia::render(
        "auth/Register",
        props! {
            "honeypot" => honeypot::issue()?,
            "socialProviders" => social_logins::providers(&cms),
            "turnstile" => turnstile::site_key(),
        },
    ))
}

pub async fn store(
    cms: Section<Cms>,
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<SignUp>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(cms.registration_enabled, 404)?;

    if !honeypot::passes(form.website.as_deref(), form.form_token.as_deref()) {
        invalid!(email => "We couldn't create your account. Please reload the page and try again.");
    }

    if !turnstile::passes(form.captcha.as_deref()).await {
        invalid!(captcha => "Please complete the check that you're not a robot.");
    }

    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
        locale: Some(i18n::current()),
    })
    .await?;

    auth.login(&user).await?;

    emit!(Registered { user_id: user.id });

    if cms.require_email_verification {
        email_verifications::send_link(&user, &verification).await?;
    }

    Ok(redirect!(dashboard::show))
}
