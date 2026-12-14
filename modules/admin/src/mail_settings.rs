//! Admin → Settings → Email: the main provider every email goes through (see
//! `support::mail_providers`), and its backups (`mail_backups`). Saving one takes over from `.env`;
//! removing the last one hands email back to `.env`.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use cms_kernel::http::precognition::Form;
use cms_kernel::models::{MailSetting, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::mail_providers::{self, ENV_MAILER, PROVIDERS};
use cms_kernel::support::public_urls::check_url;

/// Ports an SMTP server may listen on: submission, implicit TLS, the old relay port and Mailgun's.
const SMTP_PORTS: [i64; 4] = [25, 465, 587, 2525];

#[laravel::input]
#[validate(authenticated)]
pub struct MailSettingInput {
    #[validate(required, one_of("resend", "postmark", "mailgun", "sendgrid", "brevo", "smtp"))]
    provider: String,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    from_address: Option<String>,
    #[validate(max_length(100))]
    from_name: Option<String>,
    #[validate(max_length(255))]
    domain: Option<String>,
    #[validate(one_of("us", "eu"))]
    region: Option<String>,
    #[validate(max_length(255))]
    host: Option<String>,
    port: Option<i64>,
    #[validate(one_of("tls", "starttls"))]
    encryption: Option<String>,
    #[validate(max_length(255))]
    username: Option<String>,
    /// The API key or password; left empty, the saved one stays.
    #[validate(max_length(1000))]
    secret: Option<String>,
}

/// The most backups after the main provider.
pub const MAX_BACKUPS: usize = 3;

/// The saved providers, the main one first.
pub async fn providers() -> laravel::Result<Vec<MailSetting>> {
    MailSetting::query()
        .order_by(MailSetting::position.asc())
        .order_by(MailSetting::id.asc())
        .get()
        .await
}

pub async fn edit() -> laravel::Result<Page> {
    let mut saved = providers().await?.into_iter();
    let setting = saved.next();
    let has_secret = setting.as_ref().is_some_and(|setting| setting.secret.is_some());
    let backups: Vec<_> = saved
        .map(|backup| {
            let has_secret = backup.secret.is_some();
            json!({ "setting": backup, "hasSecret": has_secret })
        })
        .collect();
    let mail = &laravel::config().mail;

    Ok(inertia::render(
        "admin/EmailSettings",
        props! {
            "setting" => setting,
            "hasSecret" => has_secret,
            "backups" => backups,
            "maxBackups" => MAX_BACKUPS,
            "providers" => PROVIDERS.iter().map(|(value, label)| json!({ "value": value, "label": label })).collect::<Vec<_>>(),
            "envMailer" => mail.mailers.get(ENV_MAILER).map(|mailer| mailer.driver().to_owned()),
            "envFrom" => mail.from.to_string(),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<MailSettingInput>,
) -> laravel::Result<Redirect> {
    let current = providers().await?.into_iter().next();
    save(input, current, 0).await?;

    Entry::new("mail_settings.updated", "Changed the email provider")
        .by(user.id)
        .record()
        .await;
    inertia::flash("toast", "Email settings saved. Send a test email to check them.")?;

    Ok(Redirect::back())
}

/// Checks a provider's settings and saves them over `current`, or as a new provider at `position`.
pub(crate) async fn save(input: MailSettingInput, current: Option<MailSetting>, position: i64) -> laravel::Result<()> {
    let text = |value: Option<String>| value.map(|value| value.trim().to_owned()).unwrap_or_default();
    let domain = text(input.domain).to_ascii_lowercase();
    let host = text(input.host).to_ascii_lowercase();
    let secret = text(input.secret);
    let mut port = input.port.unwrap_or(0);
    let mut encryption = input.encryption.unwrap_or_default();
    let username = text(input.username);

    // A provider's key belongs to it: switching provider needs the new one's. An SMTP password
    // belongs to its server and account, so pointing the settings elsewhere needs it typed again:
    // otherwise whoever changes the host is sent the saved password.
    let keeps_secret = secret.is_empty()
        && current.as_ref().is_some_and(|current| {
            current.provider == input.provider
                && current.secret.is_some()
                && (input.provider != "smtp"
                    || (current.host == host && current.port == port && current.username == username))
        });
    match input.provider.as_str() {
        "smtp" => {
            if host.is_empty() {
                invalid!(host => "Enter the server's host name.");
            }
            if !laravel::config().app.env.is_local() && check_url(&format!("https://{host}")).is_err() {
                invalid!(host => "Enter a mail server on the public internet.");
            }
            if !SMTP_PORTS.contains(&port) && !(laravel::config().app.env.is_local() && port > 0 && port < 65536) {
                invalid!(port => "Use port 587, 465, 2525 or 25.");
            }
            if encryption.is_empty() {
                encryption = if port == 465 { "tls" } else { "starttls" }.to_owned();
            }
        }
        provider => {
            if secret.is_empty() && !keeps_secret {
                invalid!(secret => "Enter the API key.");
            }
            if provider == "mailgun" && (domain.is_empty() || check_url(&format!("https://{domain}")).is_err()) {
                invalid!(domain => "Enter the domain you send from in Mailgun, such as mg.example.com.");
            }
            port = 0;
            encryption.clear();
        }
    }

    let region = match input.provider.as_str() {
        "mailgun" => input.region.unwrap_or_else(|| "us".to_owned()),
        _ => String::new(),
    };
    let secret: Option<String> = match (secret.is_empty(), &current) {
        (true, Some(current)) if keeps_secret => current.secret.clone().map(|secret| secret.into_inner()),
        (true, _) => None,
        (false, _) => Some(secret),
    };

    match current {
        Some(mut current) => {
            update!(current {
                provider: &input.provider,
                from_address: text(input.from_address),
                from_name: text(input.from_name),
                domain,
                region,
                host,
                port,
                encryption,
                username,
                secret,
            })
            .await?;
        }
        None => {
            create!(MailSetting {
                provider: &input.provider,
                from_address: text(input.from_address),
                from_name: text(input.from_name),
                domain,
                region,
                host,
                port,
                encryption,
                username,
                secret,
                position,
            })
            .await?;
        }
    }
    mail_providers::forget().await
}

/// Removes the main provider: the first backup takes its place, or without one email goes out as
/// `.env` says again.
pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let mut saved = providers().await?.into_iter();
    if let Some(main) = saved.next() {
        main.delete().await?;
    }
    let promoted = match saved.next() {
        Some(mut backup) => {
            update!(backup { position: 0_i64 }).await?;
            true
        }
        None => false,
    };
    mail_providers::forget().await?;

    Entry::new(
        "mail_settings.removed",
        match promoted {
            true => "Removed the email provider; the first backup took its place",
            false => "Removed the email provider; email goes out as .env says",
        },
    )
    .by(user.id)
    .record()
    .await;
    inertia::flash(
        "toast",
        match promoted {
            true => "Provider removed. The first backup sends email now.",
            false => "Email goes out as the server's settings say again.",
        },
    )?;

    Ok(Redirect::back())
}
