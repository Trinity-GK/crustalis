//! What people book (a service: a consultation, a room, a table) and their bookings.

use laravel::model::model;
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ToSpan};
use serde_json::Value;
use ts_rs::TS;

use cms_module_pages::support::opening_hours::Hours;

/// Counts as soon as it's made, or once staff confirm it when the service asks for that.
pub const CONFIRMED: &str = "confirmed";
/// Made, waiting for staff to confirm it; it holds its time meanwhile.
pub const PENDING: &str = "pending";
/// Cancelled by the visitor or by staff; its time is free again.
pub const CANCELLED: &str = "cancelled";

#[model(table = "booking_services", hooks)]
#[derive(TS)]
#[ts(export, rename = "BookingService")]
pub struct Service {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub name: String,
    pub slug: String,
    #[default]
    pub description: String,
    pub length_minutes: i64,
    #[default]
    pub gap_minutes: i64,
    /// Opening hours, as the pages module's hours field stores them.
    #[ts(type = "string")]
    pub hours: String,
    pub time_zone: String,
    pub days_ahead: i64,
    pub notice_minutes: i64,
    pub needs_confirmation: bool,
    pub active: bool,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Service);

impl Service {
    pub fn zone(&self) -> TimeZone {
        TimeZone::get(&self.time_zone).unwrap_or(TimeZone::UTC)
    }

    pub fn opening_hours(&self) -> Option<Hours> {
        let value: Value = serde_json::from_str(&self.hours).ok()?;
        Hours::parse(&value).ok()
    }

    /// How long a booking takes.
    pub fn length(&self) -> laravel::time::Span {
        self.length_minutes.max(1).minutes()
    }

    /// The time kept free before and after each booking.
    pub fn gap(&self) -> laravel::time::Span {
        self.gap_minutes.max(0).minutes()
    }
}

#[model(hooks)]
#[derive(TS)]
#[ts(export, rename = "Booking")]
pub struct Booking {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub service_id: u64,
    #[ts(type = "string")]
    pub starts_at: Timestamp,
    #[ts(type = "string")]
    pub ends_at: Timestamp,
    /// `starts_at` while the booking holds its time; `None` once cancelled.
    #[serde(skip)]
    #[ts(skip)]
    pub held_from: Option<Timestamp>,
    pub name: String,
    pub email: String,
    pub user_id: Option<u64>,
    pub locale: String,
    /// `confirmed`, `pending` or `cancelled`.
    pub status: String,
    #[serde(skip)]
    #[ts(skip)]
    pub token: String,
    /// Raised each time the booking moves, so calendar apps replace the old entry.
    #[ts(skip)]
    pub sequence: i64,
    #[default]
    pub notes: String,
    /// For a reminder by text, when the site sends texts.
    #[ts(type = "string | null")]
    pub phone: Option<String>,
    #[ts(type = "string | null")]
    pub reminded_at: Option<Timestamp>,
    pub created_by: Option<u64>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Booking);

impl Booking {
    pub fn new_token() -> String {
        laravel::str::random(48)
    }

    pub fn cancelled(&self) -> bool {
        self.status == CANCELLED
    }
}
