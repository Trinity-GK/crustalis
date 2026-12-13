//! Sending a text for any module (`cms_kernel::support::texts::send`): within the site's monthly
//! limit it goes to the provider and is counted; past it, it's held back, counted as held, and the
//! first held text of the month tells the site's admins.

use laravel::model::create;
use laravel::time::Timestamp;
use laravel::time::civil::date;

use cms_kernel::models::Permission;
use cms_kernel::notices::{self, Audience, Notice};
use cms_kernel::support::texts::{Outcome, Text, normalize};

use crate::models::{HELD, SENT, TextMessage};
use crate::providers;

/// Texts a site may send in a calendar month (UTC) by default.
pub const DEFAULT_LIMIT: i64 = 100;

pub const LIMIT_REACHED: &str = "sms.limit_reached";

/// The site's limit for the month; `0` sends none.
pub async fn limit() -> laravel::Result<i64> {
    Ok(cms_kernel::modules::settings::of("sms".to_owned())
        .await?
        .number("monthly_limit"))
}

/// The first moment of this month, UTC.
pub fn month_start() -> Timestamp {
    let today = laravel::now()
        .timestamp()
        .to_zoned_datetime(laravel::time::tz::TimeZone::UTC)
        .date();
    date(today.year(), today.month(), 1)
        .at(0, 0, 0, 0)
        .to_zoned_datetime(laravel::time::tz::TimeZone::UTC)
        .map(|start| start.timestamp())
        .unwrap_or_else(|_| laravel::now().timestamp())
}

/// How many texts the site sent this month.
pub async fn sent_this_month() -> laravel::Result<u64> {
    TextMessage::on_site()
        .filter(TextMessage::status.eq(SENT) & TextMessage::created_at.ge(month_start()))
        .count()
        .await
}

pub async fn send(text: &Text) -> laravel::Result<Outcome> {
    let Some(to) = normalize(&text.to) else {
        return Err(laravel::Error::msg(format!("Not a phone number for {}", text.purpose)));
    };
    let limit = limit().await?;
    let ending: String = to.chars().skip(to.len().saturating_sub(3)).collect();
    let status = match i64::try_from(sent_this_month().await?).unwrap_or(i64::MAX) < limit {
        true => SENT,
        false => HELD,
    };
    if status == HELD {
        let first = TextMessage::on_site()
            .filter(TextMessage::status.eq(HELD) & TextMessage::created_at.ge(month_start()))
            .first()
            .await?
            .is_none();
        record(text, &ending, HELD).await?;
        if first {
            notices::send(
                Notice::new(
                    LIMIT_REACHED,
                    Audience::Permission(Permission::SettingsManage),
                    "Text messages have stopped: this month’s limit of :limit is used up.",
                )
                .with("limit", limit.to_string())
                .link("/admin/sms"),
            )
            .await;
        }
        return Ok(Outcome::LimitReached);
    }

    providers::deliver(&to, &text.body).await?;
    record(text, &ending, SENT).await?;
    Ok(Outcome::Queued)
}

async fn record(text: &Text, ending: &str, status: &str) -> laravel::Result<TextMessage> {
    create!(TextMessage {
        user_id: text.user_id,
        purpose: text.purpose,
        ending: ending,
        status: status,
    })
    .await
}
