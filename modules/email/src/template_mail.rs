//! The email module's side of `support::template_mail`: its templates, by key, for code that
//! sends by key (such as plugins), and sending one to an address through the usual path, with the
//! suppression list and the send log. The account emails (`core.*`) aren't offered: only the
//! kernel sends those.

use cms_kernel::support::i18n;
use cms_kernel::support::template_mail::{Template as Offered, TemplateMail, To};

use crate::mjml::Values;
use crate::models::{Kind, Template};
use crate::sending::{self, Outgoing};

pub async fn templates() -> laravel::Result<Vec<Offered>> {
    // A site's starter templates appear the first time anyone asks, not only in the admin.
    crate::starters::ensure_for_site().await?;
    Ok(Template::on_site()
        .order_by(Template::name.asc())
        .get()
        .await?
        .into_iter()
        .filter(|template| !template.key.starts_with("core."))
        .map(|template| Offered {
            marketing: template.email_kind() == Kind::Marketing,
            key: template.key,
            name: template.name,
        })
        .collect())
}

pub async fn send(mail: &TemplateMail) -> laravel::Result<Option<u64>> {
    let To::Address { address, user_id } = &mail.to else {
        return Ok(None);
    };
    if mail.template.starts_with("core.") {
        return Err(laravel::Error::msg("The account emails can't be sent by key."));
    }
    sending::send(Outgoing {
        to: address.clone(),
        user_id: *user_id,
        template: mail.template.clone(),
        locale: mail.locale.clone().unwrap_or_else(|| i18n::locales().content_default()),
        values: Values::from_json(&mail.data),
        source: mail.source.clone(),
        ..Outgoing::default()
    })
    .await?;
    Ok(Some(1))
}
