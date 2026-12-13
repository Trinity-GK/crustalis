//! Confirming a booking a service holds for staff: it counts from then on, and the person who
//! booked gets an email saying so.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use cms_kernel::models::User;

use crate::mail::Kind;
use crate::models::{CONFIRMED, PENDING};
use crate::site::send;

pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let (mut booking, service) = super::bookings::found(id).await?;
    if booking.status == PENDING {
        update!(booking { status: CONFIRMED }).await?;
        super::record(
            &user,
            "booking.confirmed",
            format!("Confirmed the booking of {}", booking.name),
            "booking",
            booking.id,
        )
        .await;
        send(booking, service, Kind::Confirmed).await?;
    }

    inertia::flash("toast", "Booking confirmed.")?;
    Ok(Redirect::back())
}
