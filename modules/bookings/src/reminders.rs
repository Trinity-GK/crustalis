//! The reminder the day before: every hour, each confirmed booking that starts within a day and
//! hasn't been reminded gets one email.

use laravel::console::{Console, command};
use laravel::model::update;
use laravel::time::ToSpan;

use cms_kernel::support::texts::{self, Text};
use cms_kernel::support::{i18n, sites};

use crate::mail::Kind;
use crate::models::{Booking, CONFIRMED, Service};
use crate::site::send;

#[command("bookings:send-reminders")]
pub async fn send_reminders(console: &mut Console) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let soon = now.checked_add(24.hours()).unwrap_or(now);
    let mut sent = 0;
    for site in sites::ids().await? {
        sites::enter(site);
        let due = Booking::on_site()
            .filter(
                Booking::status.eq(CONFIRMED)
                    & Booking::reminded_at.is_null()
                    & Booking::starts_at.gt(now)
                    & Booking::starts_at.le(soon),
            )
            .get()
            .await?;
        for mut booking in due {
            update!(booking { reminded_at: Some(now) }).await?;
            if let Some(service) = Service::on_site()
                .filter(Service::id.eq(booking.service_id))
                .first()
                .await?
            {
                if let Some(phone) = booking.phone.clone() {
                    text_reminder(&booking, &service, phone).await?;
                }
                send(booking, service, Kind::Reminder).await?;
                sent += 1;
            }
        }
    }
    sites::leave();

    if sent > 0 {
        console.info(format!("Sent {sent} booking reminders."));
    }
    Ok(())
}

/// The reminder by text, for a booking with a number: short, since texts are paid per part.
async fn text_reminder(booking: &Booking, service: &Service, phone: String) -> laravel::Result<()> {
    let local = booking.starts_at.to_zoned_datetime(service.zone());
    let time = local.strftime("%H:%M").to_string();
    let body = i18n::translate_with(
        &booking.locale,
        "Reminder: :service tomorrow at :time. To move or cancel: :url",
        &[
            ("service", &service.name),
            ("time", &time),
            ("url", &crate::site::manage_url(booking)),
        ],
    );
    texts::send(Text::new(phone, body, "bookings.reminder")).await?;
    Ok(())
}
