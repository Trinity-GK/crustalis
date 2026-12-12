//! The newsletter's own email: the sign-up confirmation. Campaigns go through the email module's
//! templates (see `delivery`).

use laravel::mail::{Mailable, Message};
use laravel::view::{data, view};

use cms_kernel::support::i18n;

/// The double opt-in link; nobody gets a campaign until they open it.
pub struct ConfirmSubscriptionEmail {
    pub url: String,
    pub site_name: String,
    pub locale: String,
}

impl Mailable for ConfirmSubscriptionEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);

        Ok(Message::new()
            .subject(i18n::translate_with(
                &self.locale,
                "Confirm your subscription to :site",
                &[("site", &self.site_name)],
            ))
            .view(view(
                "mail.verify-email",
                data! {
                    url => self.url,
                    lang => self.locale,
                    heading => t("Confirm your subscription"),
                    intro => t("Someone, hopefully you, asked to get our newsletter at this address. Use the button below to confirm."),
                    button => t("Confirm subscription"),
                    expiry => t("If you didn't sign up, ignore this email and you won't hear from us again."),
                    fallback => t("If the button doesn't work, paste this URL into your browser:"),
                },
            )))
    }
}
