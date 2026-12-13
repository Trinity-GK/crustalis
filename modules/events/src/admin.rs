//! Admin → Events: who signed up for which date, with the waiting list, filtered by event and
//! status. Staff can cancel a sign-up, which gives a freed place to the first one waiting.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_module_pages::models::Page as CmsPage;

use crate::events::EVENT;
use crate::models::{EventSignup, GOING, WAITING};
use crate::schedule::Schedule;
use crate::sign_ups::move_up;

#[laravel::query]
pub struct SignUpFilters {
    pub event: Option<u64>,
    /// `going` or `waiting`; both when absent.
    pub status: Option<String>,
}

/// The sign-ups the list's filters find; the exports module downloads the same.
pub fn filtered(filters: &SignUpFilters) -> laravel::db::Builder<EventSignup> {
    let mut query = EventSignup::on_site();
    if let Some(event) = filters.event {
        query = query.filter(EventSignup::page_id.eq(event));
    }
    if let Some(status) = filters
        .status
        .as_deref()
        .filter(|status| [GOING, WAITING].contains(status))
    {
        query = query.filter(EventSignup::status.eq(status));
    }
    query
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "EventSignUpRow")]
struct Row {
    #[serde(flatten)]
    signup: EventSignup,
    event: Option<String>,
    /// The event's time zone, the date shown in it: 19:00 is what the organiser wrote.
    time_zone: String,
}

pub async fn index(Query(filters): Query<SignUpFilters>) -> laravel::Result<Page> {
    let page = filtered(&filters)
        .order_by(EventSignup::starts_at.desc())
        .order_by(EventSignup::id.asc())
        .paginate(50)
        .await?
        .with_query_string();
    let events = CmsPage::on_site()
        .filter(CmsPage::content_type.eq(EVENT.key) & CmsPage::deleted_at.is_null())
        .order_by(CmsPage::title.asc())
        .get()
        .await?;
    let event = |id: u64| events.iter().find(|event| event.id == id);
    let signups = page.map(|signup| {
        let page = event(signup.page_id);
        Row {
            event: page.map(|page| page.title.clone()),
            time_zone: page
                .and_then(|page| Schedule::of(&EVENT.values(page)))
                .map_or_else(|| "UTC".to_owned(), |schedule| schedule.zone_name),
            signup,
        }
    });
    let events: Vec<_> = events
        .iter()
        .map(|event| json!({ "id": event.id, "title": event.title }))
        .collect();

    Ok(inertia::render(
        "admin/events/Index",
        props! {
            signups,
            events,
            "filters" => json!({ "event": filters.event, "status": filters.status }),
        },
    ))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(signup) = EventSignup::on_site().find(id).await? else {
        laravel::abort!(404);
    };
    Entry::new(
        "event.sign_up_cancelled",
        format!("Cancelled the sign-up of {}", signup.name),
    )
    .by(user.id)
    .on("event_signup", signup.id)
    .with(json!({ "page_id": signup.page_id, "starts_at": signup.starts_at.to_string() }))
    .record()
    .await;
    let (page_id, starts, had_place) = (signup.page_id, signup.starts_at, signup.status == GOING);
    signup.delete().await?;
    if had_place {
        move_up(page_id, starts).await?;
    }
    inertia::flash("toast", "Sign-up cancelled.")?;

    Ok(Redirect::back())
}
