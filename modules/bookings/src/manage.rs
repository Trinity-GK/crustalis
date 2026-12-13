//! `/bookings/manage/{token}`: the link in every booking email, to see the booking, move it to
//! another free time or cancel it. Moving sends a new calendar file that replaces the old entry.

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use cms_kernel::support::{i18n, seo};

use crate::mail::Kind;
use crate::models::{Booking, CANCELLED, Service};
use crate::site::{described, send, week_of};
use crate::slots;

#[laravel::query]
pub struct Week {
    from: Option<String>,
}

pub async fn show(Params(token): Params<String>, Query(week): Query<Week>) -> laravel::Result<Page> {
    let (booking, service) = found(&token).await?;
    seo::describe(&i18n::trans("Your booking"), None).await?;
    seo::hide_from_search();
    let upcoming = !booking.cancelled() && booking.starts_at > laravel::now().timestamp();
    let week = match upcoming && service.active {
        true => Some(week_of(&service, week.from.as_deref(), Some(booking.id)).await?),
        false => None,
    };

    Ok(inertia::render(
        "bookings/Manage",
        props! {
            token,
            "service" => described(&service),
            "booking" => json!({
                "starts": booking.starts_at.to_string(),
                "ends": booking.ends_at.to_string(),
                "name": booking.name,
                "status": booking.status,
                "upcoming": upcoming,
            }),
            "week" => week,
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct MoveInput {
    #[validate(required)]
    starts: String,
}

/// Moves the booking to another free time.
pub async fn update(Params(token): Params<String>, Valid(input): Valid<MoveInput>) -> laravel::Result<Redirect> {
    let (mut booking, service) = found(&token).await?;
    if booking.cancelled() || booking.starts_at <= laravel::now().timestamp() || !service.active {
        invalid!(starts => "This booking can’t be moved any more.");
    }
    let Ok(starts) = input.starts.parse::<Timestamp>() else {
        invalid!(starts => "Choose one of the free times.");
    };
    if slots::move_to(&service, &mut booking, starts, false).await?.is_err() {
        invalid!(starts => "Someone has just taken that time. Choose another.");
    }
    let Some(booking) = Booking::on_site().filter(Booking::id.eq(booking.id)).first().await? else {
        laravel::abort!(404);
    };
    send(booking, service, Kind::Moved).await?;

    Ok(Redirect::to(format!("/bookings/manage/{token}")).with("status", i18n::trans("Your booking has moved.")))
}

/// Cancels the booking; its time is free again.
pub async fn destroy(Params(token): Params<String>) -> laravel::Result<Redirect> {
    let (booking, service) = found(&token).await?;
    if !booking.cancelled() {
        cancel(booking, service).await?;
    }

    Ok(Redirect::to(format!("/bookings/manage/{token}")).with("status", i18n::trans("Your booking is cancelled.")))
}

/// Frees the booking's time and tells the person who booked.
pub async fn cancel(mut booking: Booking, service: Service) -> laravel::Result<()> {
    update!(booking {
        status: CANCELLED,
        held_from: None::<Timestamp>,
    })
    .await?;
    send(booking, service, Kind::Cancelled).await
}

async fn found(token: &str) -> laravel::Result<(Booking, Service)> {
    let Some(booking) = Booking::on_site().filter(Booking::token.eq(token)).first().await? else {
        laravel::abort!(404);
    };
    let Some(service) = Service::on_site()
        .filter(Service::id.eq(booking.service_id))
        .first()
        .await?
    else {
        laravel::abort!(404);
    };
    Ok((booking, service))
}
