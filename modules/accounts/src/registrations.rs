use laravel::auth::{Auth, EmailVerification};
use laravel::config::Section;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::breached_passwords::NotBreached;
use cms_kernel::config::cms::Cms;
use cms_kernel::emit;
use cms_kernel::events::Registered;
use cms_kernel::http::handlers::{dashboard, email_verifications};
use cms_kernel::models::User;
use cms_kernel::modules;
use cms_kernel::support::{honeypot, i18n, turnstile};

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
    /// The account choices ticked (`<module>.<key>`), such as the newsletter.
    #[serde(default)]
    #[validate(max_items(20))]
    choices: Vec<String>,
}

pub async fn create(cms: Section<Cms>) -> laravel::Result<Page> {
    laravel::abort_unless(cms.registration_enabled, 404)?;

    Ok(inertia::render(
        "auth/Register",
        props! {
            "honeypot" => honeypot::issue()?,
            "turnstile" => turnstile::site_key(),
            "choices" => modules::account_choices(None).await?,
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

    // A choice that fails doesn't undo the account; it can be set again under Settings → Account.
    if let Err(error) = modules::set_account_choices(&user, &form.choices, true).await {
        laravel::report(error);
    }

    Ok(redirect!(dashboard::show))
}
