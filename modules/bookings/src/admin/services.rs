//! Admin → Bookings → Services: what people can book, with its length, gap, opening hours (whose
//! dates without times are closed days), how far ahead and how soon it can be booked.

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use cms_kernel::models::User;
use cms_module_pages::support::local::ZONES;
use cms_module_pages::support::opening_hours;

use crate::models::{Booking, Service};

pub async fn index() -> laravel::Result<Page> {
    let services: Vec<Value> = Service::on_site()
        .order_by(Service::name.asc())
        .get()
        .await?
        .iter()
        .map(|service| {
            json!({
                "id": service.id,
                "name": service.name,
                "slug": service.slug,
                "minutes": service.length_minutes,
                "active": service.active,
                "needsConfirmation": service.needs_confirmation,
            })
        })
        .collect();

    Ok(inertia::render(
        "admin/bookings/services/Index",
        props! { "services" => services },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    let zone = crate::slots::site_zone().await?;
    let fresh = json!({
        "name": "",
        "slug": "",
        "description": "",
        "length_minutes": 30,
        "gap_minutes": 0,
        "hours": { "week": { "mon": [["09:00", "17:00"]], "tue": [["09:00", "17:00"]], "wed": [["09:00", "17:00"]], "thu": [["09:00", "17:00"]], "fri": [["09:00", "17:00"]] } },
        "time_zone": zone,
        "days_ahead": 30,
        "notice_minutes": 60,
        "needs_confirmation": false,
        "active": true,
    });

    Ok(inertia::render(
        "admin/bookings/services/Edit",
        props! { "service" => fresh, "id" => None::<u64>, "zones" => zones() },
    ))
}

pub async fn edit(Params(id): Params<u64>) -> laravel::Result<Page> {
    let service = found(id).await?;
    let hours: Value = serde_json::from_str(&service.hours).unwrap_or(Value::Null);
    let shown = json!({
        "name": service.name,
        "slug": service.slug,
        "description": service.description,
        "length_minutes": service.length_minutes,
        "gap_minutes": service.gap_minutes,
        "hours": hours,
        "time_zone": service.time_zone,
        "days_ahead": service.days_ahead,
        "notice_minutes": service.notice_minutes,
        "needs_confirmation": service.needs_confirmation,
        "active": service.active,
    });

    Ok(inertia::render(
        "admin/bookings/services/Edit",
        props! { "service" => shown, "id" => Some(service.id), "zones" => zones() },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ServiceInput {
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required, max_length(80), regex(r"\A[a-z0-9]+(-[a-z0-9]+)*\z"))]
    slug: String,
    #[validate(max_length(2000))]
    description: Option<String>,
    #[validate(required, min_value(5), max_value(1440))]
    length_minutes: i64,
    #[validate(min_value(0), max_value(720))]
    gap_minutes: Option<i64>,
    hours: Option<Value>,
    #[validate(required)]
    time_zone: String,
    #[validate(required, min_value(1), max_value(365))]
    days_ahead: i64,
    #[validate(min_value(0), max_value(10080))]
    notice_minutes: Option<i64>,
    #[serde(default)]
    needs_confirmation: bool,
    #[serde(default)]
    active: bool,
}

/// The input, checked: hours that parse and have times, a known zone, an address not taken.
async fn checked(input: &ServiceInput, except: Option<u64>) -> laravel::Result<String> {
    let hours = match input.hours.as_ref().map(opening_hours::accept) {
        Some(Ok(Some(hours))) => hours,
        Some(Ok(None)) | None => invalid!(hours => "Add the times it can be booked."),
        Some(Err(_)) => invalid!(hours => "Check the times: each needs a start and an end."),
    };
    if !ZONES.iter().any(|(zone, _)| *zone == input.time_zone) {
        invalid!(time_zone => "Choose a time zone from the list.");
    }
    let taken = Service::on_site()
        .filter(Service::slug.eq(input.slug.as_str()))
        .first()
        .await?
        .is_some_and(|other| Some(other.id) != except);
    if taken {
        invalid!(slug => "Another service has this address.");
    }
    Ok(hours.to_string())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<ServiceInput>,
) -> laravel::Result<Redirect> {
    let hours = checked(&input, None).await?;
    let service = create!(Service {
        name: input.name.trim(),
        slug: input.slug.as_str(),
        description: input.description.as_deref().unwrap_or_default().trim(),
        length_minutes: input.length_minutes,
        gap_minutes: input.gap_minutes.unwrap_or(0),
        hours: hours.as_str(),
        time_zone: input.time_zone.as_str(),
        days_ahead: input.days_ahead,
        notice_minutes: input.notice_minutes.unwrap_or(0),
        needs_confirmation: input.needs_confirmation,
        active: input.active,
    })
    .await?;
    super::record(
        &user,
        "booking_service.created",
        format!("Added the bookable “{}”", service.name),
        "booking_service",
        service.id,
    )
    .await;

    inertia::flash("toast", "Service added.")?;
    Ok(Redirect::to("/admin/bookings/services"))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<ServiceInput>,
) -> laravel::Result<Redirect> {
    let mut service = found(id).await?;
    let hours = checked(&input, Some(service.id)).await?;
    update!(service {
        name: input.name.trim(),
        slug: input.slug.as_str(),
        description: input.description.as_deref().unwrap_or_default().trim(),
        length_minutes: input.length_minutes,
        gap_minutes: input.gap_minutes.unwrap_or(0),
        hours: hours.as_str(),
        time_zone: input.time_zone.as_str(),
        days_ahead: input.days_ahead,
        notice_minutes: input.notice_minutes.unwrap_or(0),
        needs_confirmation: input.needs_confirmation,
        active: input.active,
    })
    .await?;
    super::record(
        &user,
        "booking_service.updated",
        format!("Changed the bookable “{}”", service.name),
        "booking_service",
        service.id,
    )
    .await;

    inertia::flash("toast", "Service saved.")?;
    Ok(Redirect::to("/admin/bookings/services"))
}

/// Removes a service with its bookings. Staff are asked first; to stop new bookings and keep the
/// old ones, they switch it off instead.
pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let service = found(id).await?;
    let (id, name) = (service.id, service.name.clone());
    db::transaction(async |_| {
        Booking::query().filter(Booking::service_id.eq(id)).delete().await?;
        service.delete().await
    })
    .await?;
    super::record(
        &user,
        "booking_service.deleted",
        format!("Removed the bookable “{name}” and its bookings"),
        "booking_service",
        id,
    )
    .await;

    inertia::flash("toast", "Service removed.")?;
    Ok(Redirect::to("/admin/bookings/services"))
}

fn zones() -> Vec<Value> {
    ZONES
        .iter()
        .map(|(value, label)| json!({ "value": value, "label": label }))
        .collect()
}

pub(super) async fn found(id: u64) -> laravel::Result<Service> {
    match Service::on_site().filter(Service::id.eq(id)).first().await? {
        Some(service) => Ok(service),
        None => laravel::abort!(404),
    }
}
