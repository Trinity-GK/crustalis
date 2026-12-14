//! `POST /admin/settings/email/test`: sends a test email to the person asking, through the mailer
//! every email uses, or through one saved provider alone (no backup steps in), and says what went
//! wrong if it didn't go out.

use laravel::inertia;
use laravel::mail;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use cms_kernel::mail::TestEmail;
use cms_kernel::models::User;
use cms_kernel::support::i18n;
use cms_kernel::support::mail_providers::{self, PROVIDERS};

#[laravel::input]
#[validate(authenticated)]
pub struct MailTestInput {
    /// A saved provider to test on its own; none tests the mailer as email uses it.
    provider: Option<u64>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<MailTestInput>,
) -> laravel::Result<Redirect> {
    let saved = mail_providers::saved().await?;
    let chosen = match input.provider {
        Some(id) => match saved.iter().find(|provider| provider.setting.id == id) {
            Some(provider) => Some(provider),
            None => laravel::validation::invalid!(test => "That provider doesn't exist anymore."),
        },
        None => saved.first(),
    };
    let provider = match chosen {
        Some(saved) => PROVIDERS
            .iter()
            .find(|(value, _)| *value == saved.setting.provider)
            .map_or(saved.setting.provider.clone(), |(_, label)| (*label).to_owned()),
        None => "the server's settings (.env)".to_owned(),
    };
    let locale = user.locale.clone().unwrap_or_else(i18n::current);

    // Sent now rather than queued, so the answer is about this attempt.
    let send = mail::to(&user).send(TestEmail { provider, locale });
    let sent = match input.provider {
        Some(id) => mail_providers::only_through(id, async { send.await }).await,
        None => send.await,
    };
    match sent {
        Ok(_) => inertia::flash("toast", "Test email sent. Check your inbox (and the spam folder).")?,
        Err(error) => {
            tracing::warn!(%error, "the test email couldn't be sent");
            let mut errors = InvalidInput::new();
            errors.add(
                "test",
                i18n::translate_with(
                    &i18n::current(),
                    "The test email couldn't be sent: :error",
                    &[("error", &error.to_string())],
                ),
            );
            return Err(errors.into());
        }
    }

    Ok(Redirect::back())
}
