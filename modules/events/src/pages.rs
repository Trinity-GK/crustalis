//! What the module adds to pages: the dates, calendar links and sign-up form under an event, its
//! `Event` structured data, and the `upcoming-events` block.

use laravel::head::schema::Thing;
use laravel::head::{self, Head};
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use serde_json::{Value, json};

use cms_kernel::modules::escape;
use cms_kernel::support::{honeypot, i18n};
use cms_module_pages::hooks::{Block, BlockInput, BlockType, Fields};
use cms_module_pages::models::{LocalizedPage, Page};

use crate::calendar;
use crate::events::{EVENT, Event};
use crate::models::{EventSignup, GOING};
use crate::schedule::Schedule;

/// The dates the section lists and offers for sign-up.
const SHOWN: usize = 10;

/// The data for `resources/js/site/PageSection.vue` under an event's page.
pub async fn section(page: &Page) -> laravel::Result<Option<Value>> {
    if page.content_type != EVENT.key {
        return Ok(None);
    }
    let Some(event) = Event::of(LocalizedPage::original(page.clone())) else {
        return Ok(None);
    };
    let now = laravel::now().timestamp();
    let upcoming: Vec<_> = event.schedule.upcoming(now).into_iter().take(SHOWN).collect();
    let link = event.link();
    let entry = event.entry(&link);
    let links = upcoming.first().map(|next| calendar::links(&entry, next));

    let sign_up = match event.sign_ups && !upcoming.is_empty() {
        true => {
            let starts: Vec<Timestamp> = upcoming.iter().map(|date| date.starts).collect();
            let taken = EventSignup::on_site()
                .filter(
                    EventSignup::page_id.eq(page.id)
                        & EventSignup::status.eq(GOING)
                        & EventSignup::starts_at.is_in(starts),
                )
                .get()
                .await?;
            let dates: Vec<Value> = upcoming
                .iter()
                .map(|date| {
                    let going = taken.iter().filter(|signup| signup.starts_at == date.starts).count() as i64;
                    json!({
                        "starts": date.starts.to_string(),
                        "left": event.capacity.map(|capacity| (capacity - going).max(0)),
                    })
                })
                .collect();
            Some(json!({ "dates": dates, "honeypot": honeypot::issue()? }))
        }
        false => None,
    };

    Ok(Some(json!({
        "id": page.id,
        "dates": upcoming.iter().map(|date| json!({ "starts": date.starts.to_string(), "ends": date.ends.to_string() })).collect::<Vec<_>>(),
        "past": upcoming.is_empty(),
        "allDay": event.schedule.all_day,
        "timeZone": event.schedule.zone_name,
        "repeats": event.schedule.repeat.rule().map(str::to_lowercase),
        "until": event.schedule.until.map(|until| until.to_string()),
        "place": event.place,
        "online": event.online,
        "capacity": event.capacity,
        "calendar": links.map(|links| json!({
            "google": links.google,
            "outlook": links.outlook,
            "ics": format!("/events.ics?event={}", page.id),
        })),
        "signUp": sign_up,
    })))
}

/// `Event` structured data for a live event's page, so search results can show its date and place.
pub fn describe(page: &LocalizedPage) {
    if page.page.content_type != EVENT.key {
        return;
    }
    let Some(event) = Event::of(page.clone()) else {
        return;
    };
    let now = laravel::now().timestamp();
    let Some(date) = event
        .schedule
        .upcoming(now)
        .first()
        .copied()
        .or_else(|| event.schedule.occurrences().last().copied())
    else {
        return;
    };

    let mut thing = Thing::new("Event")
        .set("name", event.title())
        .set("url", event.link())
        .set("startDate", moment(&event.schedule, date.starts))
        .set("endDate", moment(&event.schedule, date.ends))
        .set("eventStatus", "https://schema.org/EventScheduled");
    if let Some(excerpt) = page
        .page
        .excerpt
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        thing = thing.set("description", excerpt);
    }
    let mode = match (&event.place, &event.online) {
        (Some(_), Some(_)) => "MixedEventAttendanceMode",
        (None, Some(_)) => "OnlineEventAttendanceMode",
        _ => "OfflineEventAttendanceMode",
    };
    thing = thing.set("eventAttendanceMode", format!("https://schema.org/{mode}"));
    let mut locations = Vec::new();
    if let Some(place) = &event.place {
        locations.push(json!({ "@type": "Place", "name": place, "address": place }));
    }
    if let Some(online) = &event.online {
        locations.push(json!({ "@type": "VirtualLocation", "url": online }));
    }
    match locations.len() {
        0 => {}
        1 => thing = thing.set("location", &locations[0]),
        _ => thing = thing.set("location", locations),
    }

    head::merge(Head::new().schema(thing));
}

/// A moment as schema.org wants it: a date for all-day events, else the time with the event's
/// offset.
fn moment(schedule: &Schedule, at: Timestamp) -> String {
    let local = at.to_zoned_datetime(TimeZone::get(&schedule.zone_name).unwrap_or(TimeZone::UTC));
    match schedule.all_day {
        true => local.strftime("%Y-%m-%d").to_string(),
        false => local.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
    }
}

pub const BLOCKS: &[Block] = &[Block {
    kind: "upcoming-events",
    render: upcoming,
    classes: &[("div", &["events-upcoming"])],
}];

/// The next few events, filtered by tag: `tag: music` and `limit: 3` lines, both optional. Pages
/// are built once for everyone, so the block holds a link to `/events` and the module's script on
/// the site lists the dates (resources/js/site/FooterItem.vue): they change as time passes.
fn upcoming(source: &str) -> String {
    block(source, &i18n::trans("See upcoming events"))
}

fn block(source: &str, label: &str) -> String {
    let fields = Fields::parse(source);
    let tag: String = fields
        .get("tag")
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let limit = fields
        .get("limit")
        .and_then(|limit| limit.trim().parse::<u8>().ok())
        .unwrap_or(3)
        .clamp(1, 20);
    let href = match tag.is_empty() {
        true => "/events".to_owned(),
        false => format!("/events?tag={tag}"),
    };

    format!(
        r#"<div class="events-upcoming" data-events-tag="{tag}" data-events-limit="{limit}"><p><a href="{href}">{}</a></p></div>"#,
        escape(label)
    )
}

pub fn block_types() -> Vec<BlockType> {
    vec![
        BlockType::new("upcoming-events", "Upcoming events")
            .icon("i-lucide-calendar-days")
            .field("tag", "Only events with this tag (its slug)", BlockInput::Text)
            .field("limit", "How many", BlockInput::Text),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_keeps_only_a_clean_tag_and_a_sane_limit() {
        let html = block("tag: music\"><script>\nlimit: 99", "See");
        assert!(html.contains(r#"data-events-tag="musicscript""#), "{html}");
        assert!(html.contains(r#"data-events-limit="20""#), "{html}");
        assert!(block("", "See").contains(r#"href="/events""#));
    }
}
