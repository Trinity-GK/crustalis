//! The week view: each day's bookings, on each service's own clock, with the ones waiting for
//! confirmation marked. Staff book a time by hand for someone who called or came in.

use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::{Date, DateTime, Time};
use laravel::validation::invalid;
use serde_json::{Value, json};

use cms_kernel::models::User;
use cms_kernel::support::i18n;

use crate::mail::Kind;
use crate::models::{Booking, PENDING, Service};
use crate::site::send;
use crate::slots::{self, Booker};

#[laravel::query]
pub struct Week {
    /// Any day of the week shown, `YYYY-MM-DD`; this week by default.
    week: Option<String>,
}

pub async fn index(Query(week): Query<Week>) -> laravel::Result<Page> {
    let services: HashMap<u64, Service> = Service::on_site()
        .get()
        .await?
        .into_iter()
        .map(|service| (service.id, service))
        .collect();
    let today = laravel::now().timestamp().to_zoned_datetime(site_zone().await?).date();
    let day = week
        .week
        .as_deref()
        .and_then(|day| day.parse::<Date>().ok())
        .unwrap_or(today);
    let monday = day
        .checked_sub(i64::from(day.weekday().to_monday_zero_offset()).days())
        .unwrap_or(day);
    let days: Vec<Date> = (0..7)
        .filter_map(|offset| monday.checked_add(offset.days()).ok())
        .collect();

    // A day either side, since services' clocks differ from UTC by up to a day.
    let from = monday
        .checked_sub(1.days())
        .unwrap_or(monday)
        .at(0, 0, 0, 0)
        .to_zoned_datetime(laravel::time::tz::TimeZone::UTC);
    let to = monday
        .checked_add(8.days())
        .unwrap_or(monday)
        .at(0, 0, 0, 0)
        .to_zoned_datetime(laravel::time::tz::TimeZone::UTC);
    let (Ok(from), Ok(to)) = (from, to) else {
        laravel::abort!(404);
    };
    let bookings: Vec<Value> = Booking::on_site()
        .filter(Booking::starts_at.ge(from.timestamp()) & Booking::starts_at.lt(to.timestamp()))
        .order_by(Booking::starts_at.asc())
        .get()
        .await?
        .iter()
        .filter_map(|booking| {
            let service = services.get(&booking.service_id)?;
            let local = booking.starts_at.to_zoned_datetime(service.zone());
            days.contains(&local.date()).then(|| {
                json!({
                    "id": booking.id,
                    "day": local.date().to_string(),
                    "time": local.strftime("%H:%M").to_string(),
                    "until": booking.ends_at.to_zoned_datetime(service.zone()).strftime("%H:%M").to_string(),
                    "timeZone": service.time_zone,
                    "service": service.name,
                    "name": booking.name,
                    "email": booking.email,
                    "notes": booking.notes,
                    "phone": booking.phone,
                    "status": booking.status,
                })
            })
        })
        .collect();
    let waiting = Booking::on_site()
        .filter(Booking::status.eq(PENDING) & Booking::starts_at.gt(laravel::now().timestamp()))
        .order_by(Booking::starts_at.asc())
        .get()
        .await?;
    let first_waiting = waiting
        .first()
        .and_then(|booking| Some(slots::date_of(services.get(&booking.service_id)?, booking.starts_at).to_string()));
    let choices: Vec<Value> = {
        let mut list: Vec<&Service> = services.values().collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list.iter()
            .map(|service| json!({ "value": service.id, "label": service.name }))
            .collect()
    };

    Ok(inertia::render(
        "admin/bookings/Index",
        props! {
            "days" => days.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "today" => today.to_string(),
            "previous" => monday.checked_sub(7.days()).ok().map(|day| day.to_string()),
            "next" => monday.checked_add(7.days()).ok().map(|day| day.to_string()),
            "bookings" => bookings,
            "pending" => json!({ "count": waiting.len(), "first": first_waiting }),
            "services" => choices,
            "feed" => crate::feed::url().await?,
            "texts" => cms_kernel::support::texts::available(),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ByHand {
    #[validate(required)]
    service_id: u64,
    /// `YYYY-MM-DD` and `HH:MM` on the service's clock.
    #[validate(required)]
    date: String,
    #[validate(required)]
    time: String,
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(max_length(1000))]
    notes: Option<String>,
    #[validate(max_length(30))]
    phone: Option<String>,
    #[serde(default)]
    send_email: bool,
}

/// Books a time by hand: any time clear of other bookings, counted at once.
pub async fn store(Authenticated(user): Authenticated<User>, Valid(input): Valid<ByHand>) -> laravel::Result<Redirect> {
    let service = super::services::found(input.service_id).await?;
    let (Ok(date), Ok(time)) = (input.date.parse::<Date>(), input.time.parse::<Time>()) else {
        invalid!(time => "Enter a date and a time.");
    };
    let Ok(starts) = DateTime::from_parts(date, time).to_zoned_datetime(service.zone()) else {
        invalid!(time => "Enter a date and a time.");
    };
    let Ok(phone) = crate::site::phone_number(input.phone.as_deref()) else {
        invalid!(phone => "Enter the number with its country code, such as +31 6 1234 5678.");
    };
    let email = input.email.trim().to_lowercase();
    let locale = i18n::locales().content_default();
    let booker = Booker {
        name: input.name.trim(),
        email: &email,
        user_id: None,
        locale: &locale,
        notes: input.notes.as_deref().unwrap_or_default().trim(),
        phone,
        created_by: Some(user.id),
    };
    let Ok(booking) = slots::take(&service, starts.timestamp(), booker, true).await? else {
        invalid!(time => "Another booking is at that time.");
    };
    super::record(
        &user,
        "booking.created",
        format!("Booked {} for {}", service.name, booking.name),
        "booking",
        booking.id,
    )
    .await;
    if input.send_email {
        send(booking, service, Kind::Booked).await?;
    }

    inertia::flash("toast", "Booking made.")?;
    Ok(Redirect::to(format!("/admin/bookings?week={date}")))
}

/// Cancels a booking and tells the person who booked.
pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let (booking, service) = found(id).await?;
    if !booking.cancelled() {
        let (id, name) = (booking.id, booking.name.clone());
        crate::manage::cancel(booking, service).await?;
        super::record(
            &user,
            "booking.cancelled",
            format!("Cancelled the booking of {name}"),
            "booking",
            id,
        )
        .await;
    }

    inertia::flash("toast", "Booking cancelled.")?;
    Ok(Redirect::back())
}

pub(super) async fn found(id: u64) -> laravel::Result<(Booking, Service)> {
    let Some(booking) = Booking::on_site().filter(Booking::id.eq(id)).first().await? else {
        laravel::abort!(404);
    };
    let service = super::services::found(booking.service_id).await?;
    Ok((booking, service))
}

/// The site's time zone, from the pages settings, for what "this week" means.
async fn site_zone() -> laravel::Result<laravel::time::tz::TimeZone> {
    let zone = slots::site_zone().await?;
    Ok(laravel::time::tz::TimeZone::get(&zone).unwrap_or(laravel::time::tz::TimeZone::UTC))
}
