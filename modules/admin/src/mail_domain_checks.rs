//! `GET /admin/settings/email/domain-check`: whether the domain a provider sends from has SPF, DKIM
//! and DMARC records, for the email delivery page to show beside the provider.

use laravel::prelude::*;

use cms_kernel::support::mail_providers;
use cms_kernel::support::sender_domains::{self, DomainCheck};

#[laravel::query]
pub struct DomainCheckQuery {
    /// A saved provider; none checks the sender in the server's settings (.env).
    provider: Option<u64>,
}

pub async fn show(Query(query): Query<DomainCheckQuery>) -> laravel::Result<Json<Option<DomainCheck>>> {
    let saved = mail_providers::saved().await?;
    let chosen = query
        .provider
        .and_then(|id| saved.iter().find(|provider| provider.setting.id == id));
    let default_from = laravel::config().mail.from.email().to_owned();
    let (address, provider) = match chosen {
        Some(chosen) if !chosen.setting.from_address.is_empty() => {
            (chosen.setting.from_address.clone(), chosen.setting.provider.as_str())
        }
        Some(chosen) => (default_from, chosen.setting.provider.as_str()),
        None => (default_from, "smtp"),
    };
    let Some(domain) = sender_domains::domain_of(&address) else {
        return Ok(Json(None));
    };

    Ok(Json(Some(sender_domains::check(&domain, provider).await)))
}
