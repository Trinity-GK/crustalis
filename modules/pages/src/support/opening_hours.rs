//! Opening-hours fields: a week of times and exceptions by date, such as
//!
//! ```json
//! {"week": {"mon": [["09:00", "17:00"]], "fri": [["09:00", "12:00"], ["18:00", "02:00"]]},
//!  "exceptions": [{"date": "2026-12-25", "hours": []}]}
//! ```
//!
//! A day without times is closed; times that end earlier than they start go on past midnight and
//! belong to the day they start; an exception's times replace its weekday's (none: closed all
//! day). Whether a place is open now is worked out here, in the site's time zone.

use std::collections::BTreeMap;

use laravel::time::civil::{Date, DateTime};
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Map, Value, json};

const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
const SCHEMA_DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
/// Times a day can have.
const SPANS: usize = 4;
const EXCEPTIONS: usize = 100;
const DAY: u16 = 24 * 60;

/// What's wrong with opening hours.
#[derive(Debug, PartialEq, Eq)]
pub struct NotHours;

/// One time a place is open, in minutes from the day's midnight; `close` up to 1440, or at or before
/// `open` when it goes on past midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    open: u16,
    close: u16,
}

impl Span {
    fn past_midnight(self) -> bool {
        self.close <= self.open
    }

    /// When it ends, in minutes from the start of its day: past 1440 when it goes on past midnight.
    fn end(self) -> u16 {
        if self.past_midnight() {
            self.close + DAY
        } else {
            self.close
        }
    }

    fn text(self) -> Value {
        json!([clock(self.open), clock(self.close % DAY)])
    }
}

#[derive(Debug, PartialEq)]
pub struct Hours {
    week: [Vec<Span>; 7],
    exceptions: BTreeMap<Date, Vec<Span>>,
}

/// Whether a place is open at a moment, and when that changes.
#[derive(Debug, PartialEq)]
pub struct Status {
    pub open: bool,
    /// When it next opens or closes, on the site's clock; `None` when it doesn't within a week.
    pub changes: Option<DateTime>,
}

/// Opening hours as stored; nothing when they have no times and no exceptions.
pub fn accept(value: &Value) -> Result<Option<Value>, NotHours> {
    if value.is_null() || value.as_str() == Some("") {
        return Ok(None);
    }
    let hours = Hours::parse(value)?;
    Ok((!hours.is_empty()).then(|| hours.stored()))
}

impl Hours {
    pub fn parse(value: &Value) -> Result<Self, NotHours> {
        let Value::Object(hours) = value else {
            return Err(NotHours);
        };
        let mut week: [Vec<Span>; 7] = Default::default();
        match hours.get("week") {
            None | Some(Value::Null) => {}
            Some(Value::Object(days)) => {
                for (day, spans) in days {
                    let index = DAYS.iter().position(|name| name == day).ok_or(NotHours)?;
                    week[index] = parse_spans(spans)?;
                }
            }
            Some(_) => return Err(NotHours),
        }
        let mut exceptions = BTreeMap::new();
        let listed = match hours.get("exceptions") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(listed)) => listed.clone(),
            Some(_) => return Err(NotHours),
        };
        for exception in &listed {
            let date = exception["date"].as_str().unwrap_or_default().trim();
            // A row left blank in the form.
            if date.is_empty() && exception["hours"].as_array().is_none_or(Vec::is_empty) {
                continue;
            }
            let date = date.parse::<Date>().map_err(|_| NotHours)?;
            let spans = match &exception["hours"] {
                Value::Null => Vec::new(),
                spans => parse_spans(spans)?,
            };
            if exceptions.insert(date, spans).is_some() || exceptions.len() > EXCEPTIONS {
                return Err(NotHours);
            }
        }
        Ok(Self { week, exceptions })
    }

    fn is_empty(&self) -> bool {
        self.week.iter().all(Vec::is_empty) && self.exceptions.is_empty()
    }

    fn stored(&self) -> Value {
        let week: Map<String, Value> = DAYS
            .iter()
            .zip(&self.week)
            .filter(|(_, spans)| !spans.is_empty())
            .map(|(day, spans)| ((*day).to_owned(), texts(spans)))
            .collect();
        let exceptions: Vec<Value> = self
            .exceptions
            .iter()
            .map(|(date, spans)| json!({ "date": date.to_string(), "hours": texts(spans) }))
            .collect();
        json!({ "week": week, "exceptions": exceptions })
    }

    fn on(&self, date: Date) -> &[Span] {
        self.exceptions
            .get(&date)
            .unwrap_or(&self.week[date.weekday().to_monday_zero_offset() as usize])
    }

    /// The times it's open that start on `date` (an exception's, else its weekday's), as moments.
    /// Times that go on past midnight end the next day.
    pub fn periods(&self, date: Date, zone: &TimeZone) -> Vec<(Timestamp, Timestamp)> {
        self.on(date)
            .iter()
            .filter_map(|span| Some((moment(date, span.open, zone)?, moment(date, span.end(), zone)?)))
            .collect()
    }

    /// The times it's open from the day before `from` to `days` days after it, joined where they
    /// meet, as moments.
    fn open_times(&self, from: Date, days: i64, zone: &TimeZone) -> Vec<(Timestamp, Timestamp)> {
        let mut times = Vec::new();
        for offset in -1..=days {
            let Ok(date) = from.checked_add(offset.days()) else {
                continue;
            };
            for span in self.on(date) {
                let (Some(start), Some(end)) = (moment(date, span.open, zone), moment(date, span.end(), zone)) else {
                    continue;
                };
                times.push((start, end));
            }
        }
        times.sort();
        let mut joined: Vec<(Timestamp, Timestamp)> = Vec::new();
        for (start, end) in times {
            match joined.last_mut() {
                Some(last) if start <= last.1 => last.1 = last.1.max(end),
                _ => joined.push((start, end)),
            }
        }
        joined
    }

    pub fn status(&self, at: Timestamp, zone: &TimeZone) -> Status {
        let today = at.to_zoned_datetime(zone.clone()).date();
        let times = self.open_times(today, 8, zone);
        let horizon = moment(today, DAY * 8, zone);
        let on_clock = |moment: Timestamp| moment.to_zoned_datetime(zone.clone()).datetime();
        match times.iter().find(|(start, end)| *start <= at && at < *end) {
            Some((_, end)) => Status {
                open: true,
                changes: horizon.is_some_and(|horizon| *end < horizon).then(|| on_clock(*end)),
            },
            None => Status {
                open: false,
                changes: times
                    .iter()
                    .find(|(start, _)| *start > at)
                    .map(|(start, _)| on_clock(*start)),
            },
        }
    }

    /// The week as `openingHoursSpecification` for structured data, with the exceptions from today.
    pub fn schema(&self, today: Date) -> Vec<Value> {
        let mut specs: Vec<Value> = self
            .week
            .iter()
            .zip(SCHEMA_DAYS)
            .flat_map(|(spans, day)| {
                spans.iter().map(move |span| {
                    json!({ "@type": "OpeningHoursSpecification", "dayOfWeek": day, "opens": clock(span.open), "closes": clock(span.close % DAY) })
                })
            })
            .collect();
        for (date, spans) in self.exceptions.range(today..) {
            let closed = [Span { open: 0, close: 0 }];
            let spans: &[Span] = if spans.is_empty() { &closed } else { spans };
            for span in spans {
                let (opens, closes) = match spans == closed {
                    true => ("00:00".to_owned(), "00:00".to_owned()),
                    false => (clock(span.open), clock(span.close % DAY)),
                };
                specs.push(json!({
                    "@type": "OpeningHoursSpecification",
                    "validFrom": date.to_string(),
                    "validThrough": date.to_string(),
                    "opens": opens,
                    "closes": closes,
                }));
            }
        }
        specs
    }
}

/// `{open, changes, today, week, exceptions}`: whether it's open at `now` and when that changes (on
/// the site's clock), the week from Monday, and the exceptions from today, up to ten.
pub fn shown(stored: &Value, zone: &TimeZone, now: Timestamp) -> Option<Value> {
    let hours = Hours::parse(stored).ok()?;
    let status = hours.status(now, zone);
    let today = now.to_zoned_datetime(zone.clone()).date();
    let exceptions: Vec<Value> = hours
        .exceptions
        .range(today..)
        .take(10)
        .map(|(date, spans)| json!({ "date": date.to_string(), "hours": texts(spans) }))
        .collect();
    Some(json!({
        "open": status.open,
        "changes": status.changes.map(|at| at.strftime("%Y-%m-%dT%H:%M").to_string()),
        "today": today.to_string(),
        "week": hours.week.iter().map(|spans| texts(spans)).collect::<Vec<_>>(),
        "exceptions": exceptions,
    }))
}

fn parse_spans(value: &Value) -> Result<Vec<Span>, NotHours> {
    let Value::Array(pairs) = value else {
        return Err(NotHours);
    };
    let mut spans = Vec::new();
    for pair in pairs {
        let (open, close) = match pair {
            Value::Array(pair) if pair.len() == 2 => (pair[0].as_str(), pair[1].as_str()),
            _ => return Err(NotHours),
        };
        let (open, close) = (open.unwrap_or_default().trim(), close.unwrap_or_default().trim());
        if open.is_empty() && close.is_empty() {
            continue;
        }
        let open = minutes(open).filter(|open| *open < DAY).ok_or(NotHours)?;
        // Midnight as a closing time is the end of the day.
        let close = match minutes(close).ok_or(NotHours)? {
            0 => DAY,
            close => close,
        };
        if open == close {
            return Err(NotHours);
        }
        spans.push(Span { open, close });
    }
    spans.sort_by_key(|span| span.open);
    let overlapping = spans
        .windows(2)
        .any(|pair| pair[0].past_midnight() || pair[0].end() > pair[1].open);
    if spans.len() > SPANS || overlapping {
        return Err(NotHours);
    }
    Ok(spans)
}

/// `"09:30"` as 570; `"24:00"` is the end of the day.
fn minutes(text: &str) -> Option<u16> {
    let (hours, minutes) = text.split_once(':')?;
    let (hours, minutes) = (hours.parse::<u16>().ok()?, minutes.get(..2)?.parse::<u16>().ok()?);
    match (hours, minutes) {
        (24, 0) => Some(DAY),
        (0..=23, 0..=59) => Some(hours * 60 + minutes),
        _ => None,
    }
}

fn clock(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

fn texts(spans: &[Span]) -> Value {
    spans.iter().map(|span| span.text()).collect()
}

/// `minutes` after the start of `date` on the site's clock, as a moment; a time skipped by a
/// clock change counts as the moment after it.
fn moment(date: Date, minutes: u16, zone: &TimeZone) -> Option<Timestamp> {
    let days = i64::from(minutes / DAY);
    let date = date.checked_add(days.days()).ok()?;
    let minutes = minutes % DAY;
    let at = date.at((minutes / 60) as i8, (minutes % 60) as i8, 0, 0);
    Some(at.to_zoned_datetime(zone.clone()).ok()?.timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amsterdam() -> TimeZone {
        TimeZone::get("Europe/Amsterdam").unwrap()
    }

    /// 2026-12-18 is a Friday.
    fn at(text: &str) -> Timestamp {
        text.parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(amsterdam())
            .unwrap()
            .timestamp()
    }

    fn hours() -> Hours {
        Hours::parse(&json!({
            "week": {
                "thu": [["09:00", "17:00"]],
                "fri": [["09:00", "12:00"], ["22:00", "02:00"]],
            },
            "exceptions": [
                { "date": "2026-12-24", "hours": [] },
                { "date": "2026-12-31", "hours": [["10:00", "14:00"]] },
            ],
        }))
        .unwrap()
    }

    fn status(text: &str) -> (bool, Option<String>) {
        let status = hours().status(at(text), &amsterdam());
        (
            status.open,
            status.changes.map(|at| at.strftime("%a %Y-%m-%d %H:%M").to_string()),
        )
    }

    #[test]
    fn open_now_carries_on_past_midnight() {
        assert_eq!(status("2026-12-18T11:00"), (true, Some("Fri 2026-12-18 12:00".into())));
        assert_eq!(status("2026-12-18T13:00"), (false, Some("Fri 2026-12-18 22:00".into())));
        assert_eq!(status("2026-12-18T23:30"), (true, Some("Sat 2026-12-19 02:00".into())));
        // Saturday has no times of its own, but Friday night's go on until two.
        assert_eq!(status("2026-12-19T01:59"), (true, Some("Sat 2026-12-19 02:00".into())));
        assert_eq!(status("2026-12-19T02:00"), (false, Some("Fri 2026-12-25 09:00".into())));
    }

    #[test]
    fn periods_are_a_days_times_as_moments_past_midnight_included() {
        let date = |text: &str| text.parse::<Date>().unwrap();
        assert_eq!(
            hours().periods(date("2026-12-18"), &amsterdam()),
            vec![
                (at("2026-12-18T09:00"), at("2026-12-18T12:00")),
                (at("2026-12-18T22:00"), at("2026-12-19T02:00")),
            ]
        );
        assert!(
            hours().periods(date("2026-12-24"), &amsterdam()).is_empty(),
            "a closed day"
        );
        assert_eq!(
            hours().periods(date("2026-12-31"), &amsterdam()),
            vec![(at("2026-12-31T10:00"), at("2026-12-31T14:00"))]
        );
    }

    #[test]
    fn an_exception_replaces_its_weekday() {
        // Thursday the 24th is closed; Friday the 25th has its usual times.
        assert_eq!(status("2026-12-24T10:00"), (false, Some("Fri 2026-12-25 09:00".into())));
        // Thursday the 31st opens later and closes earlier than other Thursdays.
        assert_eq!(status("2026-12-31T09:30"), (false, Some("Thu 2026-12-31 10:00".into())));
        assert!(!status("2026-12-31T15:00").0);
    }

    #[test]
    fn open_around_the_clock_has_no_change() {
        let all_day: Map<String, Value> = DAYS
            .iter()
            .map(|day| ((*day).to_owned(), json!([["00:00", "24:00"]])))
            .collect();
        let hours = Hours::parse(&json!({ "week": all_day })).unwrap();
        assert_eq!(
            hours.status(at("2026-12-18T03:00"), &amsterdam()),
            Status {
                open: true,
                changes: None
            }
        );
    }

    #[test]
    fn hours_are_checked_and_stored_the_same_way_each_time() {
        let stored = accept(&json!({
            "week": { "mon": [["9:00", "17:00"], ["", ""]], "tue": [] },
            "exceptions": [{ "date": "", "hours": [] }, { "date": "2026-12-25" }],
        }))
        .unwrap()
        .unwrap();
        assert_eq!(
            stored,
            json!({ "week": { "mon": [["09:00", "17:00"]] }, "exceptions": [{ "date": "2026-12-25", "hours": [] }] })
        );
        assert_eq!(accept(&stored), Ok(Some(stored.clone())));
        assert_eq!(accept(&json!({ "week": {} })), Ok(None));

        for wrong in [
            json!({ "week": { "mon": [["09:00", "25:00"]] } }),
            json!({ "week": { "mon": [["09:00", "09:00"]] } }),
            json!({ "week": { "mon": [["09:00", "13:00"], ["12:00", "17:00"]] } }),
            json!({ "week": { "mon": [["22:00", "02:00"], ["23:00", "23:30"]] } }),
            json!({ "week": { "someday": [] } }),
            json!({ "exceptions": [{ "date": "2026-02-30", "hours": [] }] }),
            json!({ "exceptions": [{ "date": "2026-12-25" }, { "date": "2026-12-25" }] }),
        ] {
            assert_eq!(accept(&wrong), Err(NotHours), "{wrong}");
        }
    }

    #[test]
    fn structured_data_lists_the_week_and_coming_exceptions() {
        let specs = hours().schema("2026-12-25".parse().unwrap());
        assert!(specs.contains(
            &json!({ "@type": "OpeningHoursSpecification", "dayOfWeek": "Friday", "opens": "22:00", "closes": "02:00" })
        ));
        assert!(specs.contains(&json!({ "@type": "OpeningHoursSpecification", "validFrom": "2026-12-31", "validThrough": "2026-12-31", "opens": "10:00", "closes": "14:00" })));
        assert!(
            !specs.iter().any(|spec| spec["validFrom"] == "2026-12-24"),
            "past exceptions are left out"
        );
    }
}
