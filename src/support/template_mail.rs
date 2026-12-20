//! Template email for code that doesn't know which modules send it, such as plugins. The `email`
//! module answers for its templates and sends to an address; the `newsletter` module offers its
//! audiences and sends to them, each subscriber with their own unsubscribe link. With neither
//! installed there are no templates, and nothing is sent.

use serde_json::Value;

/// A template a module offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub key: String,
    pub name: String,
    /// Marketing email goes only to people who consented, with an unsubscribe link.
    pub marketing: bool,
}

/// A group of people who consented to marketing email, such as the newsletter's subscribers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audience {
    /// Such as `newsletter`, `newsletter:ja` or `newsletter:audience:3`.
    pub key: String,
    pub label: String,
    pub size: u64,
}

/// Who a [`TemplateMail`] goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum To {
    Address { address: String, user_id: Option<u64> },
    Audience(String),
}

/// One template email to send on the current site.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateMail {
    pub to: To,
    pub template: String,
    /// Values for the template's variables, as a JSON object.
    pub data: Value,
    /// The recipient's language; an audience's subscribers each get their own, and without one the
    /// site's default is used.
    pub locale: Option<String>,
    /// What sent it, such as `plugin:auto-email`, for the send log.
    pub source: String,
}

fn mail_hooks() -> Vec<(&'static str, &'static dyn crate::modules::MailHooks)> {
    crate::modules::hooks(&crate::modules::enabled(&laravel::config()))
}

/// The templates of the switched-on modules.
pub async fn templates() -> laravel::Result<Vec<Template>> {
    let mut templates = Vec::new();
    for (_, hooks) in mail_hooks() {
        templates.extend(hooks.mail_templates().await?);
    }
    Ok(templates)
}

/// The audiences of the switched-on modules.
pub async fn audiences() -> laravel::Result<Vec<Audience>> {
    let mut audiences = Vec::new();
    for (_, hooks) in mail_hooks() {
        audiences.extend(hooks.mail_audiences().await?);
    }
    Ok(audiences)
}

/// Sends `mail` through the first module that takes it, and how many emails that queues (an
/// audience's size); `None` when no module sends to it.
pub async fn send(mail: &TemplateMail) -> laravel::Result<Option<u64>> {
    for (_, hooks) in mail_hooks() {
        if let Some(count) = hooks.send_template(mail).await? {
            return Ok(Some(count));
        }
    }
    Ok(None)
}
