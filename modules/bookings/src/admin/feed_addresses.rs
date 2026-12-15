//! A new address for the private bookings calendar, for when someone who had the old one shouldn't
//! read the bookings any more: the old address stops working at once.

use laravel::inertia;
use laravel::prelude::*;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    crate::feed::renew().await?;

    Entry::new(
        "booking.feed_renewed",
        "Made a new address for the bookings calendar".to_owned(),
    )
    .by(user.id)
    .record()
    .await;

    inertia::flash("toast", "The calendar has a new address. The old one no longer works.")?;
    Ok(Redirect::back())
}
