//! `/admin/calendar`: scheduled and published pages and entries on a month or week grid. Dragging
//! a scheduled item to another day moves its publish time (`schedules::update`).

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_module_pages::models::{Page as CmsPage, PageStatus};
use cms_module_pages::support::content_types::{self, Action, ContentType};

#[laravel::query]
pub struct CalendarRange {
    /// The first moment shown; the start of the current month by default.
    from: Option<Timestamp>,
    /// The moment after the last one shown.
    to: Option<Timestamp>,
    /// A content type key, or empty for all the types the user may see.
    #[default]
    r#type: String,
    /// `month` or `week`: only echoed back, so the page reopens the way it was.
    #[default]
    view: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CalendarItem {
    pub id: u64,
    pub title: String,
    pub content_type: String,
    #[ts(type = "string")]
    pub published_at: Timestamp,
    /// Published, but its time hasn't come yet.
    pub scheduled: bool,
    pub edit_url: String,
    /// Scheduled, and the user may publish this type.
    pub can_reschedule: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CalendarType {
    pub key: String,
    pub plural: String,
}

/// The widest range asked for at once: a month view with the days around it.
const MAX_DAYS: i64 = 45;

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(range): Query<CalendarRange>,
) -> laravel::Result<Page> {
    let calendar = calendar(&user, range.from, range.to, &range.r#type).await?;

    Ok(inertia::render(
        "admin/calendar/Index",
        props! {
            "items" => calendar.items,
            "recent" => calendar.recent,
            "types" => calendar.types,
            "filters" => serde_json::json!({
                "type": range.r#type,
                "from": range.from,
                "view": range.view,
            }),
        },
    ))
}

/// What the calendar shows `user`.
pub struct Calendar {
    /// Published items due between the range's ends, scheduled ones included.
    pub items: Vec<CalendarItem>,
    /// The 10 that went live last.
    pub recent: Vec<CalendarItem>,
    /// The content types the user may see.
    pub types: Vec<CalendarType>,
}

/// The items of the content types `user` may see (only `kind`, unless it's empty) due from `from`
/// (30 days ago by default) to `to`, at most 45 days later; 403 when they may see none.
pub async fn calendar(
    user: &User,
    from: Option<Timestamp>,
    to: Option<Timestamp>,
    kind: &str,
) -> laravel::Result<Calendar> {
    let types = visible_types(user).await?;
    if types.is_empty() {
        laravel::abort!(403);
    }

    let now = laravel::now().timestamp();
    let from = from.unwrap_or_else(|| now.saturating_sub(30.days()).unwrap_or(now));
    let longest = from.saturating_add((MAX_DAYS * 24).hours()).unwrap_or(from);
    let to = to.filter(|to| *to > from).unwrap_or(longest).min(longest);

    let shown: Vec<&ContentType> = types
        .iter()
        .copied()
        .filter(|shown| kind.is_empty() || shown.key == kind)
        .collect();
    let keys: Vec<&str> = shown.iter().map(|kind| kind.key).collect();

    let in_range = CmsPage::on_site()
        .filter(
            CmsPage::status.eq(PageStatus::Published)
                & CmsPage::deleted_at.is_null()
                & CmsPage::content_type.is_in(keys.clone())
                & CmsPage::published_at.ge(from)
                & CmsPage::published_at.lt(to),
        )
        .order_by(CmsPage::published_at)
        .limit(500)
        .get()
        .await?;

    let recent = CmsPage::on_site()
        .filter(
            CmsPage::status.eq(PageStatus::Published)
                & CmsPage::deleted_at.is_null()
                & CmsPage::content_type.is_in(keys)
                & CmsPage::published_at.le(now),
        )
        .order_by(CmsPage::published_at.desc())
        .limit(10)
        .get()
        .await?;

    Ok(Calendar {
        items: items(user, in_range).await?,
        recent: items(user, recent).await?,
        types: types
            .iter()
            .map(|kind| CalendarType {
                key: kind.key.to_owned(),
                plural: kind.plural.to_owned(),
            })
            .collect(),
    })
}

async fn visible_types(user: &User) -> laravel::Result<Vec<&'static ContentType>> {
    let mut types = Vec::new();
    for kind in content_types::all() {
        if kind.allows(user, Action::View).await? {
            types.push(kind);
        }
    }
    Ok(types)
}

async fn items(user: &User, pages: Vec<CmsPage>) -> laravel::Result<Vec<CalendarItem>> {
    let now = laravel::now().timestamp();
    let mut items = Vec::with_capacity(pages.len());

    for page in pages {
        let Some(published_at) = page.published_at else {
            continue;
        };
        let kind = content_types::of(&page);
        let scheduled = published_at > now;

        items.push(CalendarItem {
            id: page.id,
            title: page.title,
            content_type: kind.key.to_owned(),
            published_at,
            scheduled,
            edit_url: edit_url(kind, page.id),
            can_reschedule: scheduled && kind.allows(user, Action::Publish).await?,
        });
    }

    Ok(items)
}

pub fn edit_url(kind: &ContentType, id: u64) -> String {
    match kind.key == content_types::PAGE.key {
        true => format!("/admin/pages/{id}/edit"),
        false => format!("/admin/content/{}/{id}/edit", kind.key),
    }
}
