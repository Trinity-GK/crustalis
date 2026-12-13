//! The `event` content type, and live events as the site, feeds and sign-ups read them.

use serde_json::Value;

use cms_kernel::models::Permission;
use cms_module_pages::models::{LocalizedPage, Page, PageTranslation, Tag};
use cms_module_pages::support::content_types::{ContentType, Field, FieldKind};

use crate::calendar;
use crate::schedule::Schedule;

pub const VIEW: Permission = Permission::Module("events.view");
pub const CREATE: Permission = Permission::Module("events.create");
pub const EDIT: Permission = Permission::Module("events.edit");
pub const PUBLISH: Permission = Permission::Module("events.publish");
pub const DELETE: Permission = Permission::Module("events.delete");

const REPEATS: &[(&str, &str)] = &[("weekly", "Every week"), ("monthly", "Every month")];

/// The zones an event can be in; without one it's in UTC.
pub const ZONES: &[(&str, &str)] = &[
    ("UTC", "UTC"),
    ("Europe/London", "Europe/London"),
    ("Europe/Dublin", "Europe/Dublin"),
    ("Europe/Lisbon", "Europe/Lisbon"),
    ("Europe/Amsterdam", "Europe/Amsterdam"),
    ("Europe/Berlin", "Europe/Berlin"),
    ("Europe/Brussels", "Europe/Brussels"),
    ("Europe/Paris", "Europe/Paris"),
    ("Europe/Madrid", "Europe/Madrid"),
    ("Europe/Rome", "Europe/Rome"),
    ("Europe/Zurich", "Europe/Zurich"),
    ("Europe/Vienna", "Europe/Vienna"),
    ("Europe/Stockholm", "Europe/Stockholm"),
    ("Europe/Oslo", "Europe/Oslo"),
    ("Europe/Copenhagen", "Europe/Copenhagen"),
    ("Europe/Helsinki", "Europe/Helsinki"),
    ("Europe/Warsaw", "Europe/Warsaw"),
    ("Europe/Prague", "Europe/Prague"),
    ("Europe/Athens", "Europe/Athens"),
    ("Europe/Istanbul", "Europe/Istanbul"),
    ("Europe/Kyiv", "Europe/Kyiv"),
    ("Africa/Cairo", "Africa/Cairo"),
    ("Africa/Johannesburg", "Africa/Johannesburg"),
    ("Africa/Lagos", "Africa/Lagos"),
    ("Africa/Nairobi", "Africa/Nairobi"),
    ("Asia/Dubai", "Asia/Dubai"),
    ("Asia/Kolkata", "Asia/Kolkata"),
    ("Asia/Bangkok", "Asia/Bangkok"),
    ("Asia/Jakarta", "Asia/Jakarta"),
    ("Asia/Singapore", "Asia/Singapore"),
    ("Asia/Hong_Kong", "Asia/Hong Kong"),
    ("Asia/Shanghai", "Asia/Shanghai"),
    ("Asia/Taipei", "Asia/Taipei"),
    ("Asia/Manila", "Asia/Manila"),
    ("Asia/Seoul", "Asia/Seoul"),
    ("Asia/Tokyo", "Asia/Tokyo"),
    ("Australia/Perth", "Australia/Perth"),
    ("Australia/Adelaide", "Australia/Adelaide"),
    ("Australia/Brisbane", "Australia/Brisbane"),
    ("Australia/Sydney", "Australia/Sydney"),
    ("Australia/Melbourne", "Australia/Melbourne"),
    ("Pacific/Auckland", "Pacific/Auckland"),
    ("Pacific/Honolulu", "Pacific/Honolulu"),
    ("America/Anchorage", "America/Anchorage"),
    ("America/Los_Angeles", "America/Los Angeles"),
    ("America/Vancouver", "America/Vancouver"),
    ("America/Denver", "America/Denver"),
    ("America/Phoenix", "America/Phoenix"),
    ("America/Chicago", "America/Chicago"),
    ("America/Mexico_City", "America/Mexico City"),
    ("America/New_York", "America/New York"),
    ("America/Toronto", "America/Toronto"),
    ("America/Halifax", "America/Halifax"),
    ("America/Bogota", "America/Bogota"),
    ("America/Lima", "America/Lima"),
    ("America/Santiago", "America/Santiago"),
    ("America/Buenos_Aires", "America/Buenos Aires"),
    ("America/Sao_Paulo", "America/Sao Paulo"),
];

const FIELDS: &[Field] = &[
    Field::new("starts", "Starts", FieldKind::DateTime).required(),
    Field::new("ends", "Ends", FieldKind::DateTime),
    Field::new("all_day", "All day", FieldKind::Toggle),
    Field::new("time_zone", "Time zone", FieldKind::Choice { options: ZONES }),
    Field::new("repeats", "Repeats", FieldKind::Choice { options: REPEATS }),
    Field::new("repeat_until", "Repeats until", FieldKind::Date),
    Field::new("skipped", "Dates it doesn't happen", FieldKind::LongText { max: 2000 }),
    Field::new("place", "Place", FieldKind::Text { max: 200 }),
    Field::new("online", "Online link", FieldKind::Link),
    Field::new("capacity", "Places", FieldKind::Number { min: 1, max: 100_000 }),
    Field::new("sign_ups", "Take sign-ups", FieldKind::Toggle),
];

/// Events live at `/events/{slug}`; the module serves `/events` itself, as a list and a calendar.
pub const EVENT: ContentType = ContentType::new(
    "event",
    "Event",
    "Events",
    "events",
    "i-lucide-calendar-days",
    [VIEW, CREATE, EDIT, PUBLISH, DELETE],
)
.fields(FIELDS)
.own_list()
.own_fields();

/// A live event, in the reader's language.
pub struct Event {
    pub page: LocalizedPage,
    pub schedule: Schedule,
    pub place: Option<String>,
    pub online: Option<String>,
    /// How many can sign up for each date; no limit without one.
    pub capacity: Option<i64>,
    pub sign_ups: bool,
}

impl Event {
    pub fn of(page: LocalizedPage) -> Option<Self> {
        let values = EVENT.values(&page.page);
        let schedule = Schedule::of(&values)?;
        let text = |key: &str| {
            values
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        Some(Self {
            place: text("place"),
            online: text("online"),
            capacity: values.get("capacity").and_then(Value::as_i64),
            sign_ups: values.get("sign_ups").and_then(Value::as_bool).unwrap_or(false),
            schedule,
            page,
        })
    }

    pub fn id(&self) -> u64 {
        self.page.page.id
    }

    pub fn title(&self) -> &str {
        &self.page.page.title
    }

    /// The page's full address, for feeds and mail.
    pub fn link(&self) -> String {
        format!("{}{}", cms_kernel::support::seo::site_base(), self.page.url)
    }

    pub fn entry<'a>(&'a self, url: &'a str) -> calendar::Entry<'a> {
        calendar::Entry {
            id: self.id(),
            title: self.title(),
            summary: self
                .page
                .page
                .excerpt
                .as_deref()
                .map(str::trim)
                .filter(|text| !text.is_empty()),
            url,
            place: self.place.as_deref(),
            online: self.online.as_deref(),
            changed: self.page.page.updated_at,
            schedule: &self.schedule,
        }
    }
}

/// The site's live events in `locale`, those filed under the tag `tag` when one is given.
pub async fn live(locale: &str, tag: Option<&Tag>) -> laravel::Result<Vec<Event>> {
    let mut query = Page::live().filter(Page::content_type.eq(EVENT.key));
    if let Some(tag) = tag {
        query = query.has_where(Page::tags, Tag::id.eq(tag.id));
    }
    let pages = query.order_by(Page::id.asc()).get().await?;
    localized(pages, locale).await
}

/// One live event, by its page's id.
pub async fn find(id: u64, locale: &str) -> laravel::Result<Option<Event>> {
    let pages = Page::live()
        .filter(Page::content_type.eq(EVENT.key) & Page::id.eq(id))
        .get()
        .await?;
    Ok(localized(pages, locale).await?.pop())
}

/// `page` as an event, when it's one.
pub fn of_page(page: &Page) -> Option<Schedule> {
    (page.content_type == EVENT.key)
        .then(|| Schedule::of(&EVENT.values(page)))
        .flatten()
}

async fn localized(pages: Vec<Page>, locale: &str) -> laravel::Result<Vec<Event>> {
    let ids: Vec<u64> = pages.iter().map(|page| page.id).collect();
    let translations = PageTranslation::query()
        .filter(PageTranslation::locale.eq(locale) & PageTranslation::page_id.is_in(ids))
        .get()
        .await?;
    Ok(pages
        .into_iter()
        .filter_map(|page| Event::of(LocalizedPage::best(page, &translations, locale)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::ZONES;
    use laravel::time::tz::TimeZone;

    #[test]
    fn every_offered_zone_exists() {
        for (zone, _) in ZONES {
            assert!(TimeZone::get(zone).is_ok(), "{zone}");
        }
    }
}
