//! Setting up bounce handling, for the whole installation (mail providers are chosen once, under
//! Admin → Settings → Email delivery): a webhook address and secret for the main provider and each
//! backup that reports bounces, and the bounce mailbox for SMTP. Secrets are stored encrypted and
//! never sent back to the browser.

use std::collections::BTreeMap;

use laravel::crypt::Encrypted;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::bounces::PROVIDERS;
use crate::models::{BounceSettings, WebhookSecret};
use cms_kernel::models::{MailSetting, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::public_urls::check_url;
use cms_kernel::support::sites;

/// The saved providers' names, the main one first, each once.
async fn providers() -> laravel::Result<Vec<String>> {
    let mut names: Vec<String> = Vec::new();
    for setting in MailSetting::query()
        .order_by(MailSetting::position.asc())
        .order_by(MailSetting::id.asc())
        .get()
        .await?
    {
        if !names.contains(&setting.provider) {
            names.push(setting.provider);
        }
    }
    Ok(names)
}

pub async fn edit() -> laravel::Result<Page> {
    let settings = BounceSettings::current().await?;
    let site_url = sites::url_of(sites::current_id()).await?;
    let names = providers().await?;
    let mut webhooks = Vec::new();
    for (index, provider) in names.iter().enumerate() {
        if !PROVIDERS.contains(&provider.as_str()) {
            continue;
        }
        webhooks.push(json!({
            "provider": provider,
            "main": index == 0,
            "url": format!("{site_url}/email/webhooks/{provider}"),
            "hasSecret": WebhookSecret::of(provider).await?.is_some(),
        }));
    }

    Ok(inertia::render(
        "admin/email/Bounces",
        props! {
            webhooks,
            "usesSmtp" => names.is_empty() || names.iter().any(|name| name == "smtp"),
            "settings" => json!({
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
    /// New secrets by provider name; a provider left out or empty keeps its saved one.
    #[serde(default)]
    webhook_secrets: BTreeMap<String, Option<String>>,
    /// Providers whose secret is removed, so their reports are refused.
    #[serde(default)]
    remove_secrets: Vec<String>,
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
    let port = input.mailbox_port.unwrap_or(993);
    // The mailbox is read over IMAP with TLS (`mailbox::read`), which is port 993.
    if !host.is_empty() && port != 993 && !laravel::config().app.env.is_local() {
        invalid!(mailbox_port => "Use port 993: the mailbox is read over IMAP with TLS.");
    }

    if input.webhook_secrets.iter().any(|(provider, secret)| {
        !PROVIDERS.contains(&provider.as_str()) || secret.as_ref().is_some_and(|secret| secret.len() > 500)
    }) {
        invalid!(webhook_secrets => "Enter a secret of up to 500 characters for each provider.");
    }
    if let Some(Some(secret)) = input.webhook_secrets.get("resend")
        && !secret.trim().is_empty()
        && crate::bounces::svix_key(secret).is_none()
    {
        invalid!(webhook_secrets => "Enter Resend's signing secret as it shows it, starting with whsec_.");
    }

    let current = BounceSettings::current().await?;
    let kept = |value: Option<&Option<Encrypted<String>>>| -> Option<String> {
        value.and_then(|value| value.clone()).map(|value| value.into_inner())
    };
    let username = text(&input.mailbox_username);
    // The saved password belongs to its server and account: pointing the settings elsewhere
    // needs it typed again, or it would be sent to whichever server was entered.
    let same_mailbox = current.as_ref().is_some_and(|current| {
        current.mailbox_host == host && current.mailbox_port == port && current.mailbox_username == username
    });
    let password: Option<String> = match text(&input.mailbox_password) {
        given if given.is_empty() && same_mailbox => kept(current.as_ref().map(|current| &current.mailbox_password)),
        given if given.is_empty() => None,
        given => Some(given),
    };

    match current {
        Some(mut current) => {
            update!(current {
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
                mailbox_host: host,
                mailbox_port: port,
                mailbox_username: username,
                mailbox_password: password,
            })
            .await?;
        }
    }

    for provider in &input.remove_secrets {
        WebhookSecret::query()
            .filter(WebhookSecret::provider.eq(provider.as_str()))
            .delete()
            .await?;
    }
    for (provider, secret) in &input.webhook_secrets {
        let secret = secret.as_deref().unwrap_or_default().trim();
        if secret.is_empty() || input.remove_secrets.contains(provider) {
            continue;
        }
        match WebhookSecret::first_where(WebhookSecret::provider.eq(provider.as_str())).await? {
            Some(mut saved) => {
                update!(saved {
                    secret: secret.to_owned()
                })
                .await?;
            }
            None => {
                create!(WebhookSecret {
                    provider: provider.as_str(),
                    secret: secret.to_owned(),
                })
                .await?;
            }
        }
    }

    Entry::new("email.bounce_settings_updated", "Changed how email bounces are handled")
        .by(user.id)
        .record()
        .await;
    inertia::flash("toast", "Bounce settings saved.")?;

    Ok(Redirect::back())
}
