//! Bookings for calendar apps (RFC 5545): the file in each email, which replaces the entry when a
//! booking moves (same UID, a higher SEQUENCE) and removes it when cancelled, and the staff feed.

use laravel::time::Timestamp;

use crate::models::{Booking, Service};

/// What a calendar file is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// A new or moved booking.
    Request,
    /// A cancelled one.
    Cancel,
}

/// One booking as an invitation, for an email.
pub fn invitation(booking: &Booking, service: &Service, host: &str, organizer: &str, method: Method) -> String {
    let mut out = Lines::default();
    out.push("BEGIN:VCALENDAR");
    out.push("VERSION:2.0");
    out.push("PRODID:-//CMS//Bookings//EN");
    out.push("CALSCALE:GREGORIAN");
    out.push(match method {
        Method::Request => "METHOD:REQUEST",
        Method::Cancel => "METHOD:CANCEL",
    });
    entry(&mut out, booking, service, host, Some(organizer), method);
    out.push("END:VCALENDAR");
    out.0
}

/// Every booking in `bookings` as a calendar staff subscribe to.
pub fn feed(name: &str, host: &str, bookings: &[(Booking, &Service)]) -> String {
    let mut out = Lines::default();
    out.push("BEGIN:VCALENDAR");
    out.push("VERSION:2.0");
    out.push("PRODID:-//CMS//Bookings//EN");
    out.push("CALSCALE:GREGORIAN");
    out.push("METHOD:PUBLISH");
    out.push(&format!("X-WR-CALNAME:{}", text(name)));
    for (booking, service) in bookings {
        entry(&mut out, booking, service, host, None, Method::Request);
    }
    out.push("END:VCALENDAR");
    out.0
}

fn entry(out: &mut Lines, booking: &Booking, service: &Service, host: &str, organizer: Option<&str>, method: Method) {
    out.push("BEGIN:VEVENT");
    out.push(&format!("UID:booking-{}@{host}", booking.id));
    out.push(&format!(
        "SEQUENCE:{}",
        booking.sequence + i64::from(method == Method::Cancel)
    ));
    out.push(&format!("DTSTAMP:{}", utc(booking.updated_at)));
    out.push(&format!("DTSTART:{}", utc(booking.starts_at)));
    out.push(&format!("DTEND:{}", utc(booking.ends_at)));
    let summary = match organizer {
        Some(_) => service.name.clone(),
        None => format!("{}: {}", service.name, booking.name),
    };
    out.push(&format!("SUMMARY:{}", text(&summary)));
    if organizer.is_none() {
        let mut description = format!("{} <{}>", booking.name, booking.email);
        if !booking.notes.trim().is_empty() {
            description = format!("{description}\n\n{}", booking.notes.trim());
        }
        out.push(&format!("DESCRIPTION:{}", text(&description)));
    }
    if let Some(organizer) = organizer {
        out.push(&format!("ORGANIZER:mailto:{organizer}"));
        out.push(&format!(
            "ATTENDEE;CN={}:mailto:{}",
            param(&booking.name),
            booking.email
        ));
    }
    out.push(match (method, booking.status.as_str()) {
        (Method::Cancel, _) => "STATUS:CANCELLED",
        (_, crate::models::PENDING) => "STATUS:TENTATIVE",
        _ => "STATUS:CONFIRMED",
    });
    out.push("END:VEVENT");
}

fn utc(at: Timestamp) -> String {
    at.strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// Escapes a TEXT value.
fn text(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace(['\r', '\n'], "\\n")
}

/// A parameter value, quoted, without the characters a quoted value can't hold.
fn param(value: &str) -> String {
    format!("\"{}\"", value.replace(['"', '\r', '\n'], ""))
}

/// Content lines end in CRLF and fold after 75 octets, without splitting a character.
#[derive(Default)]
struct Lines(String);

impl Lines {
    fn push(&mut self, line: &str) {
        let mut width = 0;
        for character in line.chars() {
            if width + character.len_utf8() > 75 {
                self.0.push_str("\r\n ");
                width = 1;
            }
            self.0.push(character);
            width += character.len_utf8();
        }
        self.0.push_str("\r\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_escaped_and_lines_folded() {
        assert_eq!(text("a;b,c\nd\\"), "a\\;b\\,c\\nd\\\\");
        assert_eq!(param("Ann \"Annie\"\nB"), "\"Ann AnnieB\"");
        let mut lines = Lines::default();
        lines.push(&"x".repeat(80));
        assert!(
            lines.0.starts_with(&format!("{}\r\n x", "x".repeat(75))),
            "{:?}",
            lines.0
        );
    }
}
