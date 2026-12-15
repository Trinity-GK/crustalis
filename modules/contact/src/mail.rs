use laravel::mail::{Mailable, Message};
use laravel::view::{Html, data, view};

use cms_kernel::modules::escape;
use cms_kernel::support::html::one_line;
use cms_kernel::support::i18n;

use crate::models::ContactMessage;

/// A contact form message, for the address in Settings → Contact email. Replying answers the sender.
pub struct ContactMessageEmail {
    pub message: ContactMessage,
    pub site_name: String,
    pub inbox_url: String,
    /// The language staff read email in: the site's default.
    pub locale: String,
}

impl Mailable for ContactMessageEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);
        let heading = i18n::translate_with(&self.locale, "New message on :site", &[("site", &self.site_name)]);
        let body = format!(
            "<h1>{}</h1><p><strong>{}:</strong> {} &lt;{}&gt;</p><p style=\"white-space: pre-wrap\">{}</p><p>{}</p>",
            escape(&heading),
            escape(&t("From")),
            escape(&self.message.name),
            escape(&self.message.email),
            escape(&self.message.message),
            escape(&t("Reply to this email to answer them.")),
        );

        let message = Message::new()
            .subject(i18n::translate_with(
                &self.locale,
                "New message from :name",
                &[("name", &one_line(&self.message.name))],
            ))
            .view(
                view(
                    "mail.markdown",
                    data! {
                        lang => self.locale,
                        button => t("Open the inbox"),
                        url => self.inbox_url,
                    },
                )
                .with_html("body", Html::raw(body)),
            );

        // A form needn't ask for an address; replying then goes nowhere, rather than failing the send.
        Ok(match self.message.email.is_empty() {
            true => message,
            false => message.reply_to((self.message.email.as_str(), one_line(&self.message.name).as_str())),
        })
    }
}
