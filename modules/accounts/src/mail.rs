//! The account emails this module sends, written in the recipient's language. They carry their
//! wording for the email module to restyle them (`core.reset-password`, `core.email-changed`);
//! the kernel's views (`resources/views/mail`) are what goes out when it doesn't.

use laravel::mail::{Mailable, Message};
use laravel::view::{data, view};

use cms_kernel::support::core_mail::CoreMail;
use cms_kernel::support::i18n;

/// Reset links expire after this many minutes (the framework's fixed lifetime for reset tokens).
const RESET_MINUTES: u32 = 60;

/// The password reset link, in place of the framework's English-only email.
pub struct ResetPasswordEmail {
    pub url: String,
    pub token: String,
    pub locale: String,
}

impl Mailable for ResetPasswordEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);
        let minutes = RESET_MINUTES.to_string();
        let subject = t("Reset your password");
        let intro = t(
            "We received a request to reset the password for your account. Use the button below to choose a new password.",
        );
        let button = t("Reset password");
        let expiry = i18n::translate_with(
            &self.locale,
            "This link expires in :minutes minutes. If you didn't ask to reset your password, you can ignore this email.",
            &[("minutes", &minutes)],
        );
        let fallback = t("If the button doesn't work, paste this URL into your browser:");
        let core = CoreMail::new(
            "core.reset-password",
            &self.locale,
            &[
                ("subject", subject.clone()),
                ("heading", subject.clone()),
                ("intro", intro.clone()),
                ("button", button.clone()),
                ("url", self.url.clone()),
                ("expiry", expiry.clone()),
                ("fallback", fallback.clone()),
            ],
        );

        Ok(core.mark(Message::new().subject(subject.clone()).view(view(
            "mail.reset-password",
            data! {
                url => self.url,
                lang => self.locale,
                heading => subject,
                intro => intro,
                button => button,
                expiry => expiry,
                fallback => fallback,
            },
        ))))
    }
}

/// Sent to the old address when an account's email address changes, so a takeover doesn't go
/// unnoticed.
pub struct EmailChangedEmail {
    pub new_email: String,
    pub locale: String,
}

impl Mailable for EmailChangedEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);
        let subject = t("Your email address was changed");
        let intro = i18n::translate_with(
            &self.locale,
            "The email address of your account was changed to :email.",
            &[("email", &self.new_email)],
        );
        let advice = t("If you didn't do this, reset your password from the login page right away and contact us.");
        let core = CoreMail::new(
            "core.email-changed",
            &self.locale,
            &[
                ("subject", subject.clone()),
                ("heading", subject.clone()),
                ("intro", intro.clone()),
                ("advice", advice.clone()),
            ],
        );

        Ok(core.mark(Message::new().subject(subject.clone()).view(view(
            "mail.email-changed",
            data! {
                lang => self.locale,
                heading => subject,
                intro => intro,
                advice => advice,
            },
        ))))
    }
}
