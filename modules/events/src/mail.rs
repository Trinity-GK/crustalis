//! The emails people who sign up get: where they stand, a place freed up for them, and a reminder
//! the day before. Each has the link to cancel.

use laravel::mail::{Mailable, Message};
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use laravel::view::{Html, data, view};

use cms_kernel::modules::escape;
use cms_kernel::support::i18n;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Signed up, with a place.
    Going,
    /// Signed up, on the waiting list.
    Waiting,
    /// Moved from the waiting list to a place.
    MovedUp,
    /// The date is tomorrow.
    Reminder,
}

pub struct SignUpEmail {
    pub kind: Kind,
    pub event: String,
    pub starts: Timestamp,
    pub time_zone: String,
    pub all_day: bool,
    pub place: Option<String>,
    pub event_url: String,
    pub cancel_url: String,
    pub locale: String,
}

impl SignUpEmail {
    /// The date in the event's own zone, as it's shown on the site.
    pub fn when(&self) -> String {
        let zone = TimeZone::get(&self.time_zone).unwrap_or(TimeZone::UTC);
        let local = self.starts.to_zoned_datetime(zone);
        match self.all_day {
            true => local.strftime("%Y-%m-%d").to_string(),
            false => format!("{} ({})", local.strftime("%Y-%m-%d %H:%M"), self.time_zone),
        }
    }
}

impl Mailable for SignUpEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);
        let with_event = |text: &str| i18n::translate_with(&self.locale, text, &[("event", &self.event)]);
        let (subject, intro) = match self.kind {
            Kind::Going => (
                with_event("You’re signed up for :event"),
                t("You have a place. See you there."),
            ),
            Kind::Waiting => (
                with_event("You’re on the waiting list for :event"),
                t(
                    "The date is full, so you’re on the waiting list. If a place frees up, it’s yours and we’ll email you.",
                ),
            ),
            Kind::MovedUp => (
                with_event("A place for :event"),
                t("A place freed up and it’s yours now. See you there."),
            ),
            Kind::Reminder => (with_event("Tomorrow: :event"), t("A reminder that you have a place.")),
        };
        let mut body = format!(
            "<h1>{}</h1><p>{}</p><p><strong>{}</strong><br>{}",
            escape(&subject),
            escape(&intro),
            escape(&self.event),
            escape(&self.when()),
        );
        if let Some(place) = &self.place {
            body.push_str(&format!("<br>{}", escape(place)));
        }
        body.push_str(&format!(
            "</p><p>{} <a href=\"{}\">{}</a></p>",
            escape(&t("Can’t come?")),
            escape(&self.cancel_url),
            escape(&t("Cancel your sign-up")),
        ));

        Ok(Message::new().subject(subject).view(
            view(
                "mail.markdown",
                data! {
                    lang => self.locale,
                    button => t("See the event"),
                    url => self.event_url,
                },
            )
            .with_html("body", Html::raw(body)),
        ))
    }
}
