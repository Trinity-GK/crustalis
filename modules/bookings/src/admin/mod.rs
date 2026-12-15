//! Admin → Bookings: the week's bookings day by day, bookings made by hand, confirming the ones a
//! service holds for staff, cancelling, and the services themselves.

pub mod bookings;
pub mod confirmations;
pub mod feed_addresses;
pub mod services;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

async fn record(user: &User, event: &'static str, description: String, kind: &'static str, id: u64) {
    Entry::new(event, description).by(user.id).on(kind, id).record().await;
}
