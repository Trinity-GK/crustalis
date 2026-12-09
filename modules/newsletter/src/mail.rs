//! The newsletter's email: the sign-up confirmation and the campaigns themselves.

use laravel::mail::{Mailable, Message};
use laravel::view::{Html, data, view};

use cms_kernel::support::i18n;
use cms_kernel::support::markdown;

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

/// One campaign for one subscriber, with their own unsubscribe link in the footer and the
/// `List-Unsubscribe` headers for one-click unsubscribing in mail apps (RFC 8058).
pub struct CampaignEmail {
    pub subject: String,
    pub body: String,
    pub unsubscribe_url: String,
    pub locale: String,
}

impl Mailable for CampaignEmail {
    fn build(&self) -> laravel::Result<Message> {
        let html = Html::raw(markdown::to_safe_html(&self.body));

        Ok(Message::new()
            .subject(&self.subject)
            .header("List-Unsubscribe", format!("<{}>", self.unsubscribe_url))
            .header("List-Unsubscribe-Post", "List-Unsubscribe=One-Click")
            .view(
                view(
                    "mail.markdown",
                    data! {
                        lang => self.locale,
                        fine_print => i18n::translate(&self.locale, "Don't want these emails? Unsubscribe:"),
                        fine_print_url => self.unsubscribe_url,
                    },
                )
                .with_html("body", html),
            ))
    }
}
