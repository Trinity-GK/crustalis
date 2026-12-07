//! Email the application sends, written in the recipient's language.

use laravel::mail::{Mailable, Message};
use laravel::view::{data, view};

use crate::support::i18n;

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

        Ok(Message::new()
            .subject(t("Reset your password"))
            .view(view(
                "mail.reset-password",
                data! {
                    url => self.url,
                    lang => self.locale,
                    heading => t("Reset your password"),
                    intro => t("We received a request to reset the password for your account. Use the button below to choose a new password."),
                    button => t("Reset password"),
                    expiry => i18n::translate_with(
                        &self.locale,
                        "This link expires in :minutes minutes. If you didn't ask to reset your password, you can ignore this email.",
                        &[("minutes", &minutes)],
                    ),
                    fallback => t("If the button doesn't work, paste this URL into your browser:"),
                },
            )))
    }
}

/// Tells the owner that someone with their password keeps entering wrong two-factor codes.
pub struct TwoFactorAlertEmail {
    pub locale: String,
}

impl Mailable for TwoFactorAlertEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);

        Ok(Message::new()
            .subject(t("Someone is trying to sign in to your account"))
            .view(view(
                "mail.two-factor-alert",
                data! {
                    lang => self.locale,
                    heading => t("Someone is trying to sign in to your account"),
                    intro => t("Your password was entered correctly, followed by many wrong two-factor codes. Two-factor sign-in is paused for your account for today."),
                    advice => t("If this wasn't you, someone knows your password. Change it now, and sign out your other devices."),
                },
            )))
    }
}
