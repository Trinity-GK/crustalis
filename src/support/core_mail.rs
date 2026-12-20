//! The account emails the kernel sends (password reset, email confirmation, the two-factor alert,
//! email changed) can be restyled by a module, such as `email`, without depending on one.
//!
//! Each carries its template key and translated wording in a private header. The `cms` mailer
//! (`mail_providers`) reads it, asks the switched-on modules for a restyled version, and sends that,
//! or the built-in one if no module answers or the module fails. The header never leaves: the
//! mailer removes it before any provider or `.env` mailer sees the email.

use std::collections::BTreeMap;

use laravel::mail::{Email, Message};
use serde::{Deserialize, Serialize};

/// The private header the account emails are marked with.
pub const HEADER: &str = "X-Cms-Core-Mail";

/// An account email as the kernel wrote it: which one, for which site and language, and its
/// wording, already translated (`subject`, `heading`, `intro`, and `url`, `button`, `expiry`,
/// `fallback` or `advice` as the email has them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreMail {
    /// `core.reset-password`, `core.verify-email`, `core.two-factor-alert` or `core.email-changed`.
    pub key: String,
    pub site_id: u64,
    pub locale: String,
    pub values: BTreeMap<String, String>,
}

/// A restyled email, ready to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restyled {
    pub subject: String,
    pub html: String,
    pub text: String,
}

impl CoreMail {
    pub fn new(key: &str, locale: &str, values: &[(&str, String)]) -> Self {
        Self {
            key: key.to_owned(),
            site_id: crate::support::sites::current_id(),
            locale: locale.to_owned(),
            values: values
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()))
                .collect(),
        }
    }

    /// `message`, marked so the mailer can offer it to the modules.
    pub fn mark(&self, message: Message) -> Message {
        match serde_json::to_string(self) {
            Ok(json) => message.header(HEADER, json),
            Err(_) => message,
        }
    }

    /// The account email `email` carries, if it's one.
    pub fn of(email: &Email) -> Option<Self> {
        email
            .headers()
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(HEADER))
            .and_then(|(_, json)| serde_json::from_str(json).ok())
    }
}

/// The first switched-on module's version of `mail`, or `None` for the built-in one. A module that
/// fails is logged and skipped: an account email always goes out.
pub async fn restyle(mail: &CoreMail) -> Option<Restyled> {
    let modules = crate::modules::enabled(&laravel::config());
    for (name, hooks) in crate::modules::hooks::<dyn crate::modules::MailHooks>(&modules) {
        match hooks.restyle_mail(mail).await {
            Ok(Some(restyled)) => return Some(restyled),
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(module = name, key = %mail.key, %error, "couldn't restyle an account email; sending the built-in one");
            }
        }
    }
    None
}
