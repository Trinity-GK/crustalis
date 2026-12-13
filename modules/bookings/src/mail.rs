//! The emails people who book get, each with a calendar file and the link to move or cancel.

use laravel::mail::{Attachment, Mailable, Message};
use laravel::view::{Html, data, view};

use cms_kernel::modules::escape;
use cms_kernel::support::i18n;

use crate::calendar::{self, Method};
use crate::models::{Booking, Service};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Booked, and it counts.
    Booked,
    /// Booked, waiting for staff to confirm.
    Requested,
    /// Staff confirmed it.
    Confirmed,
    /// Moved to another time.
    Moved,
    /// Cancelled, by them or by staff.
    Cancelled,
    /// It's tomorrow.
    Reminder,
}

pub struct BookingEmail {
    pub kind: Kind,
    pub booking: Booking,
    pub service: Service,
    pub manage_url: String,
    pub host: String,
    pub organizer: String,
}

impl BookingEmail {
    /// The time on the service's clock, with its zone.
    pub fn when(&self) -> String {
        let local = self.booking.starts_at.to_zoned_datetime(self.service.zone());
        format!("{} ({})", local.strftime("%Y-%m-%d %H:%M"), self.service.time_zone)
    }
}

impl Mailable for BookingEmail {
    fn build(&self) -> laravel::Result<Message> {
        let locale = &self.booking.locale;
        let t = |text: &str| i18n::translate(locale, text);
        let with_name = |text: &str| i18n::translate_with(locale, text, &[("service", &self.service.name)]);
        let (subject, intro) = match self.kind {
            Kind::Booked => (
                with_name("Booked: :service"),
                t("Your booking is made. The calendar file adds it to your calendar."),
            ),
            Kind::Requested => (
                with_name("Requested: :service"),
                t("We’ve got your booking. It counts once we confirm it, and we’ll email you then."),
            ),
            Kind::Confirmed => (with_name("Confirmed: :service"), t("Your booking is confirmed.")),
            Kind::Moved => (
                with_name("Moved: :service"),
                t("Your booking has a new time. The calendar file updates it in your calendar."),
            ),
            Kind::Cancelled => (
                with_name("Cancelled: :service"),
                t("Your booking is cancelled. The calendar file removes it from your calendar."),
            ),
            Kind::Reminder => (with_name("Tomorrow: :service"), t("A reminder of your booking.")),
        };
        let body = format!(
            "<h1>{}</h1><p>{}</p><p><strong>{}</strong><br>{}</p>",
            escape(&subject),
            escape(&intro),
            escape(&self.service.name),
            escape(&self.when()),
        );
        let method = match self.kind {
            Kind::Cancelled => Method::Cancel,
            _ => Method::Request,
        };
        let ics = calendar::invitation(&self.booking, &self.service, &self.host, &self.organizer, method);
        let content_type = match method {
            Method::Request => "text/calendar; charset=utf-8; method=REQUEST",
            Method::Cancel => "text/calendar; charset=utf-8; method=CANCEL",
        };

        Ok(Message::new()
            .subject(subject)
            .view(
                view(
                    "mail.markdown",
                    data! {
                        lang => locale,
                        button => match self.kind {
                            Kind::Cancelled => t("See your booking"),
                            _ => t("Move or cancel your booking"),
                        },
                        url => self.manage_url,
                    },
                )
                .with_html("body", Html::raw(body)),
            )
            .attach(Attachment::from_bytes(ics.into_bytes(), "booking.ics").content_type(content_type)))
    }
}
