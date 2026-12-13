//! Notices by text: each recipient who chose Text message for the kind and has a checked number.

use laravel::event::{Event, listener};

use cms_kernel::models::User;
use cms_kernel::notices::{self, Channel, Notice};
use cms_kernel::support::i18n;
use cms_kernel::support::texts::{Outcome, Text};

use crate::models::Phone;

#[listener]
pub async fn sms_notice(event: Event<Notice>) {
    // The listeners stay registered while the module is switched off.
    if !crate::enabled() {
        return;
    }
    if let Err(error) = text_notice(&event).await {
        laravel::report(error);
    }
}

pub async fn text_notice(notice: &Notice) -> laravel::Result<()> {
    // The notice about the limit itself would only be held back.
    if notice.kind == crate::sending::LIMIT_REACHED {
        return Ok(());
    }
    for user in notices::recipients(&notice.to, notice.actor).await? {
        let Some(phone) = Phone::query()
            .filter(Phone::user_id.eq(user.id) & Phone::verified_at.is_not_null())
            .first()
            .await?
        else {
            continue;
        };
        if !notices::wants(&user, notice.kind, Channel::Sms).await? {
            continue;
        }
        let body = format!("{}: {}", laravel::config().app.name, notice.text(&locale_of(&user)));
        let outcome = crate::sending::send(&Text::new(phone.number, body, "sms.notice").for_user(user.id)).await?;
        if outcome == Outcome::LimitReached {
            break;
        }
    }
    Ok(())
}

fn locale_of(user: &User) -> String {
    user.locale.clone().unwrap_or_else(|| i18n::locales().content_default())
}
