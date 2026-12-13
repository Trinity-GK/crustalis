//! The site's texts this month against its limit, and the latest ones, for `sms.manage`.

use laravel::inertia::{self, Page, props};

use crate::models::TextMessage;
use crate::providers::Provider;
use crate::sending::{limit, month_start, sent_this_month};

pub async fn index() -> laravel::Result<Page> {
    let config = laravel::config();
    let messages = TextMessage::on_site()
        .filter(TextMessage::created_at.ge(month_start()))
        .order_by(TextMessage::id.desc())
        .limit(100)
        .get()
        .await?;

    Ok(inertia::render(
        "admin/sms/Index",
        props! {
            "sent" => sent_this_month().await?,
            "limit" => limit().await?,
            "provider" => Provider::of(config.section::<crate::SmsConfig>()).name(),
            // Not `messages`: that's the shared prop holding the interface's translations.
            "texts" => messages,
        },
    ))
}
