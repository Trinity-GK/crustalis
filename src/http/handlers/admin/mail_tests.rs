//! `POST /admin/settings/email/test`: sends a test email to the person asking, through the mailer
//! every email uses, and says what went wrong if it didn't go out.

use laravel::inertia;
use laravel::mail;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::mail::TestEmail;
use crate::models::User;
use crate::support::i18n;
use crate::support::mail_providers::{self, PROVIDERS};

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let provider = match mail_providers::saved().await? {
        Some(saved) => PROVIDERS
            .iter()
            .find(|(value, _)| *value == saved.setting.provider)
            .map_or(saved.setting.provider.clone(), |(_, label)| (*label).to_owned()),
        None => "the server's settings (.env)".to_owned(),
    };
    let locale = user.locale.clone().unwrap_or_else(i18n::current);

    // Sent now rather than queued, so the answer is about this attempt.
    match mail::to(&user).send(TestEmail { provider, locale }).await {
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
