//! Email the application sends, written in the recipient's language. The account emails carry
//! their wording for a module to restyle them (`support::core_mail`); the views here are what goes
//! out when none does.

use laravel::mail::{Mailable, Message};
use laravel::view::{data, view};

use crate::support::core_mail::CoreMail;
use crate::support::i18n;

/// Tells the owner that someone with their password keeps entering wrong two-factor codes.
pub struct TwoFactorAlertEmail {
    pub locale: String,
}

impl Mailable for TwoFactorAlertEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);
        let subject = t("Someone is trying to sign in to your account");
        let intro = t(
            "Your password was entered correctly, followed by many wrong two-factor codes. Two-factor sign-in is paused for your account for today.",
        );
        let advice =
            t("If this wasn't you, someone knows your password. Change it now, and sign out your other devices.");
        let core = CoreMail::new(
            "core.two-factor-alert",
            &self.locale,
            &[
                ("subject", subject.clone()),
                ("heading", subject.clone()),
                ("intro", intro.clone()),
                ("advice", advice.clone()),
            ],
        );

        Ok(core.mark(Message::new().subject(subject.clone()).view(view(
            "mail.two-factor-alert",
            data! {
                lang => self.locale,
                heading => subject,
                intro => intro,
                advice => advice,
            },
        ))))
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
        let subject = t("Confirm your email address");
        let intro = t("Use the button below to confirm that this address is yours.");
        let button = t("Confirm email address");
        let expiry = t(
            "This link expires in 60 minutes. If you didn't create an account or change your email address, you can ignore this email.",
        );
        let fallback = t("If the button doesn't work, paste this URL into your browser:");
        let core = CoreMail::new(
            "core.verify-email",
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
            "mail.verify-email",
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
