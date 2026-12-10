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

/// The link that confirms an email address, in place of the framework's English-only email.
pub struct VerifyEmailEmail {
    pub url: String,
    pub locale: String,
}

impl Mailable for VerifyEmailEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);

        Ok(Message::new()
            .subject(t("Confirm your email address"))
            .view(view(
                "mail.verify-email",
                data! {
                    url => self.url,
                    lang => self.locale,
                    heading => t("Confirm your email address"),
                    intro => t("Use the button below to confirm that this address is yours."),
                    button => t("Confirm email address"),
                    expiry => t("This link expires in 60 minutes. If you didn't create an account or change your email address, you can ignore this email."),
                    fallback => t("If the button doesn't work, paste this URL into your browser:"),
                },
            )))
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

        Ok(Message::new()
            .subject(t("Your email address was changed"))
            .view(view(
                "mail.email-changed",
                data! {
                    lang => self.locale,
                    heading => t("Your email address was changed"),
                    intro => i18n::translate_with(
                        &self.locale,
                        "The email address of your account was changed to :email.",
                        &[("email", &self.new_email)],
                    ),
                    advice => t("If you didn't do this, reset your password from the login page right away and contact us."),
                },
            )))
    }
}

/// A one-time sign-in link.
pub struct MagicLinkEmail {
    pub url: String,
    pub locale: String,
}

impl Mailable for MagicLinkEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);

        Ok(Message::new()
            .subject(t("Your sign-in link"))
            .view(view(
                "mail.verify-email",
                data! {
                    url => self.url,
                    lang => self.locale,
                    heading => t("Your sign-in link"),
                    intro => t("Use the button below to sign in. The link works once."),
                    button => t("Sign in"),
                    expiry => t("This link expires in 15 minutes. If you didn't ask for it, you can ignore this email; nobody can sign in without it."),
                    fallback => t("If the button doesn't work, paste this URL into your browser:"),
                },
            )))
    }
}

/// Sent from Admin → Settings → Email to check that the chosen provider delivers.
pub struct TestEmail {
    pub provider: String,
    pub locale: String,
}

impl Mailable for TestEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);

        Ok(Message::new().subject(t("Test email")).view(view(
            "mail.test",
            data! {
                lang => self.locale,
                heading => t("Test email"),
                intro => i18n::translate_with(
                    &self.locale,
                    "This email was sent through :provider. If you're reading it, email works.",
                    &[("provider", &self.provider)],
                ),
            },
        )))
    }
}
