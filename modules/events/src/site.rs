//! `/events`: what's coming as a list, with past events below, or a month or week as a calendar
//! grid; and `/events.ics`, the same events for calendar apps.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::Date;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::support::{i18n, seo, settings};
use cms_module_pages::models::Tag;
use cms_module_pages::site::tags::live_tag;

use crate::calendar;
use crate::events::{self, Event};
use crate::schedule::Occurrence;

/// How many past events the list keeps, newest first.
const PAST: usize = 20;

#[laravel::query]
pub struct Filters {
    /// `list` (the default), `month` or `week`.
    view: Option<String>,
    /// For `month`: `YYYY-MM`; for `week`: any day of it, `YYYY-MM-DD`. Now when absent.
    at: Option<String>,
    /// A tag's slug: only events filed under it.
    tag: Option<String>,
}

/// One date of an event, as the list and the grid show it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "EventDate")]
pub struct Shown {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub excerpt: Option<String>,
    pub place: Option<String>,
    pub online: bool,
    pub starts: String,
    pub ends: String,
    pub all_day: bool,
    /// The event's own time zone: times are shown in it.
    pub time_zone: String,
    /// `weekly`, `monthly`, or nothing for a single date.
    pub repeats: Option<String>,
}

impl Shown {
    fn of(event: &Event, occurrence: &Occurrence) -> Self {
        Self {
            id: event.id(),
            title: event.title().to_owned(),
            url: event.page.url.clone(),
            excerpt: event.page.page.excerpt.clone().filter(|text| !text.trim().is_empty()),
            place: event.place.clone(),
            online: event.online.is_some(),
            starts: occurrence.starts.to_string(),
            ends: occurrence.ends.to_string(),
            all_day: event.schedule.all_day,
            time_zone: event.schedule.zone_name.clone(),
            repeats: event.schedule.repeat.rule().map(str::to_lowercase),
        }
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "EventDay")]
pub struct Day {
    pub date: String,
    /// In the month shown, rather than a day of the weeks around it.
    pub inside: bool,
    pub today: bool,
    pub dates: Vec<Shown>,
}

pub async fn index(request: Request) -> laravel::Result<Page> {
    let filters: Filters = request.query().await?;
    let locale = i18n::current();
    let tag = match filters.tag.as_deref().filter(|slug| !slug.is_empty()) {
        Some(slug) => Some(live_tag(slug).await?),
        None => None,
    };
    let events = events::live(&locale, tag.as_ref()).await?;
    let title = match &tag {
        Some(tag) => i18n::translate_with(&locale, "Events: :tag", &[("tag", &tag.name)]),
        None => i18n::trans("Events"),
    };
    seo::describe(&title, None).await?;

    let today = laravel::now().date();
    let view = filters.view.as_deref().unwrap_or("list");
    let feed = match &tag {
        Some(tag) => format!("/events.ics?tag={}", tag.slug),
        None => "/events.ics".to_owned(),
    };
    let tag_link = tag.as_ref().map(Tag::link);

    if view == "month" || view == "week" {
        let at = filters.at.as_deref().and_then(|at| match view {
            "month" => format!("{at}-01").parse::<Date>().ok(),
            _ => at.parse::<Date>().ok(),
        });
        let grid = Grid::new(view, at.unwrap_or(today));
        let days = grid.days(&events, today);
        return Ok(inertia::render(
            "events/Index",
            props! {
                title, view, feed, "tag" => tag_link, days,
                "period" => grid.period(), "previous" => grid.previous(), "next" => grid.next(), "today" => grid.today(today),
            },
        ));
    }

    let now = laravel::now().timestamp();
    let mut upcoming: Vec<(Occurrence, &Event)> = events
        .iter()
        .filter_map(|event| event.schedule.upcoming(now).first().map(|next| (*next, event)))
        .collect();
    upcoming.sort_by_key(|(next, _)| next.starts);
    let mut past: Vec<(Occurrence, &Event)> = events
        .iter()
        .filter(|event| event.schedule.upcoming(now).is_empty())
        .filter_map(|event| event.schedule.occurrences().last().map(|last| (*last, event)))
        .collect();
    past.sort_by_key(|(last, _)| std::cmp::Reverse(last.starts));
    past.truncate(PAST);

    let upcoming: Vec<Shown> = upcoming.iter().map(|(next, event)| Shown::of(event, next)).collect();
    let past: Vec<Shown> = past.iter().map(|(last, event)| Shown::of(event, last)).collect();
    Ok(inertia::render(
        "events/Index",
        props! { title, view, feed, "tag" => tag_link, upcoming, past },
    ))
}

/// The weeks of a month, Monday to Sunday, or one week.
struct Grid {
    month: bool,
    /// The month's first day, or the week's Monday.
    first: Date,
    from: Date,
    to: Date,
}

impl Grid {
    fn new(view: &str, at: Date) -> Self {
        let monday = |day: Date| {
            day.checked_sub(i64::from(day.weekday().to_monday_zero_offset()).days())
                .unwrap_or(day)
        };
        match view {
            "month" => {
                let first = at.first_of_month();
                let last = at.last_of_month();
                let sunday = last
                    .checked_add(i64::from(6 - last.weekday().to_monday_zero_offset()).days())
                    .unwrap_or(last);
                Self {
                    month: true,
                    first,
                    from: monday(first),
                    to: sunday,
                }
            }
            _ => {
                let first = monday(at);
                Self {
                    month: false,
                    first,
                    from: first,
                    to: first.checked_add(6.days()).unwrap_or(first),
                }
            }
        }
    }

    fn days(&self, events: &[Event], today: Date) -> Vec<Day> {
        let mut days: Vec<Day> = Vec::new();
        let mut day = self.from;
        while day <= self.to {
            days.push(Day {
                date: day.to_string(),
                inside: !self.month || day.month() == self.first.month(),
                today: day == today,
                dates: Vec::new(),
            });
            day = match day.tomorrow() {
                Ok(next) => next,
                Err(_) => break,
            };
        }
        let mut found: Vec<(Occurrence, &Event)> = events
            .iter()
            .flat_map(|event| {
                event
                    .schedule
                    .occurrences()
                    .into_iter()
                    .filter(|occurrence| occurrence.day >= self.from && occurrence.day <= self.to)
                    .map(move |occurrence| (occurrence, event))
            })
            .collect();
        found.sort_by_key(|(occurrence, _)| occurrence.starts);
        for (occurrence, event) in found {
            let index = (occurrence.day - self.from).get_days() as usize;
            if let Some(day) = days.get_mut(index) {
                day.dates.push(Shown::of(event, &occurrence));
            }
        }
        days
    }

    /// The month as `YYYY-MM`, or the week's Monday.
    fn period(&self) -> String {
        match self.month {
            true => self.first.strftime("%Y-%m").to_string(),
            false => self.first.to_string(),
        }
    }

    fn previous(&self) -> String {
        let span = if self.month { 1.month() } else { 1.week() };
        Self::at(self.month, self.first.checked_sub(span).unwrap_or(self.first))
    }

    fn next(&self) -> String {
        let span = if self.month { 1.month() } else { 1.week() };
        Self::at(self.month, self.first.checked_add(span).unwrap_or(self.first))
    }

    fn today(&self, today: Date) -> String {
        Self::at(self.month, today)
    }

    fn at(month: bool, day: Date) -> String {
        match month {
            true => day.strftime("%Y-%m").to_string(),
            false => day.to_string(),
        }
    }
}

#[laravel::query]
pub struct UpcomingFilters {
    tag: Option<String>,
    limit: Option<u8>,
}

/// `/events.json`: the next dates, for the `upcoming-events` block's script.
pub async fn upcoming(request: Request) -> laravel::Result<Response> {
    let filters: UpcomingFilters = request.query().await?;
    let locale = i18n::current();
    let tag = match filters.tag.as_deref().filter(|slug| !slug.is_empty()) {
        Some(slug) => Tag::in_use().filter(Tag::slug.eq(slug)).first().await?,
        None => None,
    };
    if filters.tag.as_deref().is_some_and(|slug| !slug.is_empty()) && tag.is_none() {
        return Ok(Json(serde_json::json!({ "dates": [] })).into_response());
    }
    let events = events::live(&locale, tag.as_ref()).await?;
    let now = laravel::now().timestamp();
    let mut next: Vec<(Occurrence, &Event)> = events
        .iter()
        .filter_map(|event| event.schedule.upcoming(now).first().map(|date| (*date, event)))
        .collect();
    next.sort_by_key(|(date, _)| date.starts);
    let dates: Vec<Shown> = next
        .iter()
        .take(usize::from(filters.limit.unwrap_or(3).clamp(1, 20)))
        .map(|(date, event)| Shown::of(event, date))
        .collect();

    Ok(Json(serde_json::json!({ "dates": dates }))
        .into_response()
        .with_header("cache-control", "public, max-age=300"))
}

#[laravel::query]
pub struct FeedFilters {
    tag: Option<String>,
    /// One event, by id: what "Apple Calendar" in an event's links downloads.
    event: Option<u64>,
}

/// `/events.ics`: every live event, those under a tag, or one; each repeating event once with its
/// rule, so calendar apps show the same dates as the site.
pub async fn feed(request: Request) -> laravel::Result<Response> {
    let filters: FeedFilters = request.query().await?;
    let locale = i18n::current();
    let site = settings::current().await?;
    let events = match (filters.event, filters.tag.as_deref()) {
        (Some(id), _) => events::find(id, &locale).await?.into_iter().collect(),
        (None, Some(slug)) => events::live(&locale, Some(&live_tag(slug).await?)).await?,
        (None, None) => events::live(&locale, None).await?,
    };
    if filters.event.is_some() && events.is_empty() {
        laravel::abort!(404);
    }

    let base = cms_kernel::support::seo::site_base();
    let host = url::Url::parse(&base)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| "localhost".to_owned());
    let links: Vec<String> = events.iter().map(Event::link).collect();
    let entries: Vec<calendar::Entry> = events
        .iter()
        .zip(&links)
        .map(|(event, link)| event.entry(link))
        .collect();
    let name = match &events[..] {
        [only] if filters.event.is_some() => only.title().to_owned(),
        _ => i18n::translate_with(&locale, ":site events", &[("site", &site.site_name)]),
    };
    let file = match filters.event {
        Some(id) => format!("event-{id}.ics"),
        None => "events.ics".to_owned(),
    };

    Ok(calendar::feed(&name, &host, &entries)
        .into_response()
        .with_header("content-type", "text/calendar; charset=utf-8")
        .with_header("content-disposition", format!("inline; filename=\"{file}\""))
        .with_header("cache-control", "public, max-age=900"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_month_grid_runs_monday_to_sunday() {
        let grid = Grid::new("month", "2027-02-10".parse().unwrap());
        assert_eq!(
            (grid.from.to_string(), grid.to.to_string()),
            ("2027-02-01".into(), "2027-02-28".into())
        );
        let grid = Grid::new("month", "2027-01-10".parse().unwrap());
        assert_eq!(
            (grid.from.to_string(), grid.to.to_string()),
            ("2026-12-28".into(), "2027-01-31".into())
        );
        assert_eq!((grid.previous(), grid.next()), ("2026-12".into(), "2027-02".into()));
        let week = Grid::new("week", "2027-01-07".parse().unwrap());
        assert_eq!(
            (week.period(), week.to.to_string()),
            ("2027-01-04".into(), "2027-01-10".into())
        );
    }
}
