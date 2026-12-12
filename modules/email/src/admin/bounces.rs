//! Setting up bounce handling, for the whole installation (the mail provider is chosen once, under
//! Admin → Settings → Email): the webhook address and secret for the provider, and the bounce
//! mailbox for SMTP. Secrets are stored encrypted and never sent back to the browser.

use laravel::crypt::Encrypted;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::bounces::PROVIDERS;
use crate::models::BounceSettings;
use cms_kernel::models::{MailSetting, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::public_urls::check_url;
use cms_kernel::support::sites;

pub async fn edit() -> laravel::Result<Page> {
    let settings = BounceSettings::current().await?;
    let provider = MailSetting::query()
        .first()
        .await?
        .map(|setting| setting.provider)
        .unwrap_or_else(|| "smtp".to_owned());
    let webhook = match PROVIDERS.contains(&provider.as_str()) {
        true => Some(format!(
            "{}/email/webhooks/{provider}",
            sites::url_of(sites::current_id()).await?
        )),
        false => None,
    };

    Ok(inertia::render(
        "admin/email/Bounces",
        props! {
            provider,
            webhook,
            "settings" => json!({
                "hasSecret": settings.as_ref().is_some_and(|settings| settings.webhook_secret_text().is_some()),
                "mailboxHost": settings.as_ref().map(|settings| settings.mailbox_host.clone()).unwrap_or_default(),
                "mailboxPort": settings.as_ref().map_or(993, |settings| settings.mailbox_port),
                "mailboxUsername": settings.as_ref().map(|settings| settings.mailbox_username.clone()).unwrap_or_default(),
                "hasPassword": settings.as_ref().is_some_and(|settings| !settings.mailbox_password_text().is_empty()),
                "checkedAt": settings.as_ref().and_then(|settings| settings.mailbox_checked_at),
                "error": settings.as_ref().and_then(|settings| settings.mailbox_error.clone()),
            }),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct BounceInput {
    /// Empty keeps the saved one.
    #[validate(max_length(500))]
    webhook_secret: Option<String>,
    #[serde(default)]
    remove_secret: bool,
    /// Empty switches the bounce mailbox off.
    #[validate(max_length(255))]
    mailbox_host: Option<String>,
    #[validate(min_value(1), max_value(65535))]
    mailbox_port: Option<i64>,
    #[validate(max_length(255))]
    mailbox_username: Option<String>,
    /// Empty keeps the saved one.
    #[validate(max_length(500))]
    mailbox_password: Option<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<BounceInput>,
) -> laravel::Result<Redirect> {
    let text = |value: &Option<String>| value.as_deref().unwrap_or_default().trim().to_owned();
    let host = text(&input.mailbox_host).to_ascii_lowercase();
    if !host.is_empty() && !laravel::config().app.env.is_local() && check_url(&format!("https://{host}")).is_err() {
        invalid!(mailbox_host => "Enter a mail server on the public internet.");
    }

    let current = BounceSettings::current().await?;
    let kept = |value: Option<&Option<Encrypted<String>>>| -> Option<String> {
        value.and_then(|value| value.clone()).map(|value| value.into_inner())
    };
    let secret: Option<String> = match (input.remove_secret, text(&input.webhook_secret)) {
        (true, _) => None,
        (false, given) if given.is_empty() => kept(current.as_ref().map(|current| &current.webhook_secret)),
        (false, given) => Some(given),
    };
    let password: Option<String> = match text(&input.mailbox_password) {
        given if given.is_empty() => kept(current.as_ref().map(|current| &current.mailbox_password)),
        given => Some(given),
    };
    let port = input.mailbox_port.unwrap_or(993);
    let username = text(&input.mailbox_username);

    match current {
        Some(mut current) => {
            update!(current {
                webhook_secret: secret,
                mailbox_host: host,
                mailbox_port: port,
                mailbox_username: username,
                mailbox_password: password,
                mailbox_error: None::<String>,
            })
            .await?;
        }
        None => {
            create!(BounceSettings {
                webhook_secret: secret,
                mailbox_host: host,
                mailbox_port: port,
                mailbox_username: username,
                mailbox_password: password,
            })
            .await?;
        }
    }

    Entry::new("email.bounce_settings_updated", "Changed how email bounces are handled")
        .by(user.id)
        .record()
        .await;
    inertia::flash("toast", "Bounce settings saved.")?;

    Ok(Redirect::back())
}
