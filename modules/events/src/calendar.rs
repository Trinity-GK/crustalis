//! Events for calendar apps: iCalendar (RFC 5545) for feeds and downloads, and "add to calendar"
//! links for Google and Outlook. A repeating event is one entry with its repeat rule and skipped
//! dates, in its own time zone, so the calendar shows the same dates as the site.

use laravel::time::Timestamp;
use laravel::time::civil::{Date, DateTime};
use url::form_urlencoded;

use crate::schedule::{Occurrence, Schedule};

/// What a calendar entry needs to know about an event.
pub struct Entry<'a> {
    pub id: u64,
    pub title: &'a str,
    pub summary: Option<&'a str>,
    pub url: &'a str,
    pub place: Option<&'a str>,
    pub online: Option<&'a str>,
    pub changed: Timestamp,
    pub schedule: &'a Schedule,
}

/// A whole calendar: `name` is what apps call it when someone subscribes.
pub fn feed(name: &str, host: &str, entries: &[Entry]) -> String {
    let mut out = Lines::default();
    out.push("BEGIN:VCALENDAR");
    out.push("VERSION:2.0");
    out.push(&format!("PRODID:-//{}//Events//EN", text(name)));
    out.push("CALSCALE:GREGORIAN");
    out.push("METHOD:PUBLISH");
    out.push(&format!("X-WR-CALNAME:{}", text(name)));
    for entry in entries {
        event(&mut out, host, entry);
    }
    out.push("END:VCALENDAR");
    out.0
}

fn event(out: &mut Lines, host: &str, entry: &Entry) {
    let schedule = entry.schedule;
    let occurrences = schedule.occurrences();
    let first = schedule.starts;

    out.push("BEGIN:VEVENT");
    out.push(&format!("UID:event-{}@{host}", entry.id));
    out.push(&format!("DTSTAMP:{}", utc(entry.changed)));
    out.push(&format!("SUMMARY:{}", text(entry.title)));
    out.push(&format!("DTSTART{}", moment(schedule, first)));
    out.push(&format!("DTEND{}", moment(schedule, schedule.end_of(first))));
    if let (Some(frequency), Some(last)) = (schedule.repeat.rule(), occurrences.last()) {
        // The site lists a repeat with no end for two years; the feed stops where the site does.
        let until = match schedule.all_day {
            true => day(last.day),
            false => utc(last.starts),
        };
        out.push(&format!("RRULE:FREQ={frequency};UNTIL={until}"));
        for skipped in &schedule.skipped {
            out.push(&format!(
                "EXDATE{}",
                moment(schedule, skipped.to_datetime(first.time()))
            ));
        }
    }
    if let Some(place) = entry.place {
        out.push(&format!("LOCATION:{}", text(place)));
    }
    let mut description = entry.summary.unwrap_or_default().to_owned();
    if let Some(online) = entry.online {
        description = format!("{description}\n\n{online}").trim().to_owned();
    }
    if !description.is_empty() {
        out.push(&format!("DESCRIPTION:{}", text(&description)));
    }
    out.push(&format!("URL:{}", entry.url));
    out.push("END:VEVENT");
}

/// `;VALUE=DATE:…`, `;TZID=…:…` or `:…Z`, after a property name.
fn moment(schedule: &Schedule, at: DateTime) -> String {
    match (schedule.all_day, schedule.zone_name.as_str()) {
        (true, _) => format!(";VALUE=DATE:{}", day(at.date())),
        (false, "UTC") => format!(":{}Z", at.strftime("%Y%m%dT%H%M%S")),
        (false, zone) => format!(";TZID={zone}:{}", at.strftime("%Y%m%dT%H%M%S")),
    }
}

fn utc(at: Timestamp) -> String {
    at.strftime("%Y%m%dT%H%M%SZ").to_string()
}

fn day(date: Date) -> String {
    date.strftime("%Y%m%d").to_string()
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

/// Links that open a calendar's "new event" form with one date of the event filled in.
pub struct Links {
    pub google: String,
    pub outlook: String,
}

pub fn links(entry: &Entry, occurrence: &Occurrence) -> Links {
    let schedule = entry.schedule;
    let mut details = entry.summary.unwrap_or_default().to_owned();
    details = format!("{details}\n\n{}", entry.url).trim().to_owned();
    if let Some(online) = entry.online {
        details = format!("{details}\n{online}");
    }
    let place = entry.place.or(entry.online).unwrap_or_default();

    let (dates, outlook_start, outlook_end) = match schedule.all_day {
        true => {
            let last = occurrence
                .day
                .checked_add(schedule.ends.date() - schedule.starts.date())
                .unwrap_or(occurrence.day);
            let after = last.tomorrow().unwrap_or(last);
            (
                format!("{}/{}", day(occurrence.day), day(after)),
                occurrence.day.to_string(),
                after.to_string(),
            )
        }
        false => (
            format!("{}/{}", utc(occurrence.starts), utc(occurrence.ends)),
            occurrence.starts.to_string(),
            occurrence.ends.to_string(),
        ),
    };

    let google = form_urlencoded::Serializer::new(String::new())
        .append_pair("action", "TEMPLATE")
        .append_pair("text", entry.title)
        .append_pair("dates", &dates)
        .append_pair("details", &details)
        .append_pair("location", place)
        .append_pair("ctz", &schedule.zone_name)
        .finish();
    let outlook = form_urlencoded::Serializer::new(String::new())
        .append_pair("path", "/calendar/action/compose")
        .append_pair("rru", "addevent")
        .append_pair("subject", entry.title)
        .append_pair("startdt", &outlook_start)
        .append_pair("enddt", &outlook_end)
        .append_pair("allday", if schedule.all_day { "true" } else { "false" })
        .append_pair("body", &details)
        .append_pair("location", place)
        .finish();

    Links {
        google: format!("https://calendar.google.com/calendar/render?{google}"),
        outlook: format!("https://outlook.live.com/calendar/0/action/compose?{outlook}"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use serde_json::{Value, json};

    fn schedule(values: Value) -> Schedule {
        let values: BTreeMap<String, Value> = serde_json::from_value(values).unwrap();
        Schedule::of(&values).unwrap()
    }

    fn entry<'a>(schedule: &'a Schedule, title: &'a str) -> Entry<'a> {
        Entry {
            id: 7,
            title,
            summary: Some("Bring shoes"),
            url: "https://example.com/events/run",
            place: Some("Park, north gate"),
            online: None,
            changed: "2027-01-01T00:00:00Z".parse().unwrap(),
            schedule,
        }
    }

    #[test]
    fn a_weekly_event_is_one_entry_with_its_rule_and_skipped_date() {
        let run = schedule(json!({
            "starts": "2027-01-04T19:00", "ends": "2027-01-04T20:30", "time_zone": "Europe/Amsterdam",
            "repeats": "weekly", "repeat_until": "2027-02-01", "skipped": "2027-01-18",
        }));
        let ics = feed("Example", "example.com", &[entry(&run, "Run; club, weekly")]);
        for line in [
            "UID:event-7@example.com",
            "SUMMARY:Run\\; club\\, weekly",
            "DTSTART;TZID=Europe/Amsterdam:20270104T190000",
            "DTEND;TZID=Europe/Amsterdam:20270104T203000",
            "RRULE:FREQ=WEEKLY;UNTIL=20270201T180000Z",
            "EXDATE;TZID=Europe/Amsterdam:20270118T190000",
            "LOCATION:Park\\, north gate",
        ] {
            assert!(ics.contains(&format!("{line}\r\n")), "{line} in\n{ics}");
        }
        assert_eq!(ics.matches("BEGIN:VEVENT").count(), 1);
    }

    #[test]
    fn all_day_events_use_dates_and_long_lines_fold() {
        let fair = schedule(json!({ "starts": "2027-05-01T00:00", "ends": "2027-05-02T00:00", "all_day": true }));
        let title = "日本語のとても長いイベントの名前".repeat(3);
        let ics = feed("Example", "example.com", &[entry(&fair, &title)]);
        assert!(
            ics.contains("DTSTART;VALUE=DATE:20270501\r\n") && ics.contains("DTEND;VALUE=DATE:20270503\r\n"),
            "{ics}"
        );
        assert!(ics.lines().all(|line| line.len() <= 76), "{ics}");
        assert!(ics.contains("\r\n "), "folded");
    }

    #[test]
    fn links_fill_in_one_date() {
        let run = schedule(json!({ "starts": "2027-01-04T19:00", "time_zone": "Europe/Amsterdam" }));
        let occurrence = run.occurrences()[0];
        let links = links(&entry(&run, "Run"), &occurrence);
        assert!(
            links.google.contains("dates=20270104T180000Z%2F20270104T190000Z"),
            "{}",
            links.google
        );
        assert!(links.google.contains("ctz=Europe%2FAmsterdam"));
        assert!(
            links.outlook.contains("startdt=2027-01-04T18%3A00%3A00Z"),
            "{}",
            links.outlook
        );
    }
}
