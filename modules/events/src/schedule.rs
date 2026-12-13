//! When an event happens: its first date, how long it lasts and how it repeats, read from the
//! event's fields, and every date that follows. Times are wall-clock times in the event's own time
//! zone, so a weekly 19:00 stays 19:00 across a change to or from summer time.

use std::collections::BTreeMap;

use laravel::time::civil::{Date, DateTime};
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ToSpan};
use serde_json::Value;

/// At most this many dates, so a repeat with no end stays a finite list.
pub const LIMIT: usize = 500;
/// A repeat with no end date goes on for this many years after the first date.
const OPEN_ENDED_YEARS: i16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Once,
    Weekly,
    Monthly,
}

impl Repeat {
    pub fn rule(self) -> Option<&'static str> {
        match self {
            Repeat::Once => None,
            Repeat::Weekly => Some("WEEKLY"),
            Repeat::Monthly => Some("MONTHLY"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Schedule {
    pub starts: DateTime,
    /// For an all-day event, the last day; otherwise the time it ends on the first date.
    pub ends: DateTime,
    pub all_day: bool,
    pub zone: TimeZone,
    /// The zone's name, `UTC` when the event names none or one that doesn't exist.
    pub zone_name: String,
    pub repeat: Repeat,
    pub until: Option<Date>,
    /// Dates the repeat skips, as days in the event's zone.
    pub skipped: Vec<Date>,
}

/// One date the event happens on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Occurrence {
    pub starts: Timestamp,
    pub ends: Timestamp,
    /// The day it starts on, in the event's zone.
    pub day: Date,
}

impl Schedule {
    /// The schedule in an event's field values; `None` without a valid start.
    pub fn of(values: &BTreeMap<String, Value>) -> Option<Self> {
        let text = |key: &str| {
            values
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
        };
        let starts: DateTime = text("starts")?.parse().ok()?;
        let all_day = values.get("all_day").and_then(Value::as_bool).unwrap_or(false);
        let zone_name = text("time_zone")
            .filter(|name| TimeZone::get(name).is_ok())
            .unwrap_or("UTC");
        let zone = TimeZone::get(zone_name).unwrap_or(TimeZone::UTC);

        let ends = text("ends").and_then(|ends| ends.parse::<DateTime>().ok());
        let ends = match (all_day, ends) {
            (true, Some(ends)) if ends.date() >= starts.date() => ends.date().to_datetime(Default::default()),
            (true, _) => starts.date().to_datetime(Default::default()),
            (false, Some(ends)) if ends > starts => ends,
            (false, _) => starts.checked_add(1.hour()).unwrap_or(starts),
        };
        let starts = match all_day {
            true => starts.date().to_datetime(Default::default()),
            false => starts,
        };

        let repeat = match text("repeats") {
            Some("weekly") => Repeat::Weekly,
            Some("monthly") => Repeat::Monthly,
            _ => Repeat::Once,
        };
        let until = text("repeat_until").and_then(|until| until.parse::<Date>().ok());
        let skipped = text("skipped")
            .map(|lines| {
                lines
                    .split(['\n', ','])
                    .filter_map(|line| line.trim().parse::<Date>().ok())
                    .collect()
            })
            .unwrap_or_default();

        Some(Self {
            starts,
            ends,
            all_day,
            zone,
            zone_name: zone_name.to_owned(),
            repeat,
            until,
            skipped,
        })
    }

    /// Every date, in order: at most [`LIMIT`], and two years' worth when the repeat has no end.
    pub fn occurrences(&self) -> Vec<Occurrence> {
        let last_day = self.until.unwrap_or_else(|| {
            self.starts
                .date()
                .checked_add(OPEN_ENDED_YEARS.years())
                .unwrap_or(self.starts.date())
        });
        let mut found = Vec::new();
        for step in 0.. {
            if found.len() >= LIMIT {
                break;
            }
            let Some((starts, exists)) = self.nth(step) else {
                break;
            };
            if step > 0 && (self.repeat == Repeat::Once || starts.date() > last_day) {
                break;
            }
            if !exists || self.skipped.contains(&starts.date()) {
                continue;
            }
            if let Some(occurrence) = self.at(starts) {
                found.push(occurrence);
            }
        }
        found
    }

    /// The dates that haven't ended by `now`.
    pub fn upcoming(&self, now: Timestamp) -> Vec<Occurrence> {
        self.occurrences()
            .into_iter()
            .filter(|occurrence| occurrence.ends > now)
            .collect()
    }

    /// The dates that overlap `from` up to `to`.
    pub fn between(&self, from: Timestamp, to: Timestamp) -> Vec<Occurrence> {
        self.occurrences()
            .into_iter()
            .filter(|occurrence| occurrence.ends > from && occurrence.starts < to)
            .collect()
    }

    /// The date that starts at `starts`, if the event has one then.
    pub fn find(&self, starts: Timestamp) -> Option<Occurrence> {
        self.occurrences()
            .into_iter()
            .find(|occurrence| occurrence.starts == starts)
    }

    /// The `step`-th date's start, and whether that date exists: adding months clamps the 31st to
    /// the 30th, and a repeat skips those months instead, as calendars do.
    fn nth(&self, step: i64) -> Option<(DateTime, bool)> {
        let date = self.starts.date();
        let (day, exists) = match self.repeat {
            Repeat::Once | Repeat::Weekly => (date.checked_add((step * 7).days()).ok()?, true),
            Repeat::Monthly => {
                let moved = date.checked_add(step.months()).ok()?;
                (moved, moved.day() == date.day())
            }
        };
        Some((day.to_datetime(self.starts.time()), exists))
    }

    /// When a date that starts at `starts` ends: as long as the first one, and for an all-day
    /// event the midnight after its last day.
    pub fn end_of(&self, starts: DateTime) -> DateTime {
        match self.all_day {
            true => starts
                .date()
                .checked_add(self.ends.date() - self.starts.date())
                .and_then(|last| last.tomorrow())
                .map(|after| after.to_datetime(Default::default()))
                .unwrap_or(starts),
            false => starts
                .checked_add(self.ends.duration_since(self.starts))
                .unwrap_or(starts),
        }
    }

    fn at(&self, starts: DateTime) -> Option<Occurrence> {
        let begin = starts.to_zoned_datetime(self.zone.clone()).ok()?;
        let end = self.end_of(starts).to_zoned_datetime(self.zone.clone()).ok()?;
        Some(Occurrence {
            starts: begin.timestamp(),
            ends: end.timestamp(),
            day: starts.date(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schedule(values: Value) -> Schedule {
        let values: BTreeMap<String, Value> = serde_json::from_value(values).unwrap();
        Schedule::of(&values).expect("a schedule")
    }

    fn days(schedule: &Schedule) -> Vec<String> {
        schedule
            .occurrences()
            .iter()
            .map(|occurrence| occurrence.day.to_string())
            .collect()
    }

    #[test]
    fn a_weekly_event_skips_its_cancelled_date_and_stops_at_its_end() {
        let event = schedule(json!({
            "starts": "2027-01-04T19:00", "ends": "2027-01-04T21:00", "time_zone": "Europe/Amsterdam",
            "repeats": "weekly", "repeat_until": "2027-02-01", "skipped": "2027-01-18",
        }));
        assert_eq!(days(&event), ["2027-01-04", "2027-01-11", "2027-01-25", "2027-02-01"]);
        let first = event.occurrences()[0];
        assert_eq!(first.starts.to_string(), "2027-01-04T18:00:00Z");
        assert_eq!(first.ends.to_string(), "2027-01-04T20:00:00Z");
    }

    #[test]
    fn the_wall_clock_time_holds_across_summer_time() {
        let event = schedule(json!({
            "starts": "2027-03-22T19:00", "time_zone": "Europe/Amsterdam", "repeats": "weekly", "repeat_until": "2027-04-05",
        }));
        let starts: Vec<String> = event
            .occurrences()
            .iter()
            .map(|occurrence| occurrence.starts.to_string())
            .collect();
        assert_eq!(
            starts,
            ["2027-03-22T18:00:00Z", "2027-03-29T17:00:00Z", "2027-04-05T17:00:00Z"]
        );
    }

    #[test]
    fn a_monthly_repeat_skips_months_without_the_day() {
        let event =
            schedule(json!({ "starts": "2027-01-31T10:00", "repeats": "monthly", "repeat_until": "2027-05-31" }));
        assert_eq!(days(&event), ["2027-01-31", "2027-03-31", "2027-05-31"]);
    }

    #[test]
    fn an_all_day_event_covers_its_days_in_its_zone() {
        let event = schedule(json!({
            "starts": "2027-05-01T00:00", "ends": "2027-05-02T00:00", "all_day": true, "time_zone": "Asia/Tokyo",
        }));
        let [only] = event.occurrences()[..] else {
            panic!("one date")
        };
        assert_eq!(only.starts.to_string(), "2027-04-30T15:00:00Z");
        assert_eq!(only.ends.to_string(), "2027-05-02T15:00:00Z");
    }

    #[test]
    fn an_unknown_zone_is_utc_and_an_open_repeat_is_finite() {
        let event = schedule(json!({ "starts": "2027-01-01T09:00", "time_zone": "Mars/Olympus", "repeats": "weekly" }));
        assert_eq!(event.zone_name, "UTC");
        assert_eq!(event.occurrences().len(), 105);
        assert!(Schedule::of(&BTreeMap::new()).is_none());
    }
}
