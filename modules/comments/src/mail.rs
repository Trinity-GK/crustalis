//! The email moderators get about a new comment.

use laravel::mail::{Mailable, Message};
use laravel::view::{Html, data, view};

use cms_kernel::modules::escape;
use cms_kernel::support::html::one_line;
use cms_kernel::support::i18n;

pub struct NewCommentEmail {
    pub page_title: String,
    pub name: String,
    pub email: String,
    /// The comment, rendered and sanitised.
    pub html: String,
    /// Whether it waits for approval, or is already shown (a returning commenter).
    pub pending: bool,
    pub url: String,
    pub locale: String,
}

impl Mailable for NewCommentEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);
        let heading = i18n::translate_with(&self.locale, "New comment on “:title”", &[("title", &self.page_title)]);
        let state = match self.pending {
            true => t("It waits for your approval."),
            false => t("It was approved automatically: this person was approved before."),
        };
        let body = format!(
            "<h1>{}</h1><p><strong>{}</strong> &lt;{}&gt;</p><blockquote>{}</blockquote><p>{}</p>",
            escape(&heading),
            escape(&self.name),
            escape(&self.email),
            self.html,
            escape(&state),
        );

        Ok(Message::new().subject(one_line(&heading)).view(
            view(
                "mail.markdown",
                data! {
                    lang => self.locale,
                    button => t("Open the moderation queue"),
                    url => self.url,
                },
            )
            .with_html("body", Html::raw(body)),
        ))
    }
}
