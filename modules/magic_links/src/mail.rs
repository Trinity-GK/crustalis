use laravel::mail::{Mailable, Message};
use laravel::view::{data, view};

use cms_kernel::support::i18n;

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
