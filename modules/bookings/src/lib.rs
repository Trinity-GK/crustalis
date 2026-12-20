//! Bookings (docs/features/bookings.md): services people book in free slots of their opening
//! hours, with a confirmation email and calendar file, a link to move or cancel, a reminder the day
//! before, and a week view for staff with bookings made by hand and a private calendar feed. Off
//! with `BOOKINGS_ENABLED=false`, removed with `npm run module:remove bookings`.

pub mod admin;
pub mod calendar;
mod demo;
mod feed;
pub mod mail;
pub mod manage;
pub mod models;
pub mod reminders;
pub mod site;
pub mod slots;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::schedule::{self as tasks, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{
    AccountHooks, Extensions, Module, PublicPage, PublicPagesFuture, SectionFuture, SeedHooks, Task,
};
use cms_kernel::support::i18n::{self, Bundle};
use cms_kernel::support::sites::Scoped;

use crate::models::Booking;

pub static MODULE: Bookings = Bookings;

pub struct Bookings;

/// Staff need this for Admin → Bookings: the week, bookings by hand, confirming, cancelling and
/// the services.
pub const MANAGE: Permission = Permission::Module("bookings.manage");

#[derive(Debug, Clone, Section)]
pub struct BookingsConfig {
    /// Whether services can be booked and the admin is served.
    #[env("BOOKINGS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Bookings {
    fn name(&self) -> &'static str {
        "bookings"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn SeedHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<BookingsConfig>().enabled
    }

    fn site_scoped(&self) -> &'static [Scoped] {
        &[
            Scoped::Site("booking_service", "booking_services"),
            Scoped::Site("booking", "bookings"),
        ]
    }

    /// The list of services and each one that takes bookings.
    fn public_pages(&self) -> PublicPagesFuture<'_> {
        Box::pin(async {
            let services = models::Service::on_site()
                .filter(models::Service::active.eq(true))
                .order_by(models::Service::id)
                .get()
                .await?;
            let mut pages = vec![PublicPage::new("/bookings", i18n::trans("Bookings"), "Bookings")];
            pages.extend(services.into_iter().map(|service| {
                PublicPage::new(format!("/bookings/{}", service.slug), service.name, "Bookings")
                    .key(format!("service:{}", service.id))
            }));
            Ok(pages)
        })
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/bookings", site::index);
            route
                .get("/bookings/calendar.ics", feed::show)
                .middleware(Throttle::per_minute(30).bucket("booking-feed"));
            route.get("/bookings/manage/{token}", manage::show);
            route
                .put("/bookings/manage/{token}", manage::update)
                .middleware(Throttle::per_minute(10).bucket("bookings"));
            route
                .delete("/bookings/manage/{token}", manage::destroy)
                .middleware(Throttle::per_minute(10).bucket("bookings"));
            route.get("/bookings/{service}", site::show);
            route
                .post("/bookings/{service}", site::store)
                .middleware(Throttle::per_minute(10).bucket("bookings"));
        }
        if role.serves_admin() {
            route
                .prefix("/admin/bookings")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::bookings::index);
                    route.post("/", admin::bookings::store);
                    route.delete("/{booking}", admin::bookings::destroy);
                    route.post("/{booking}/confirmation", admin::confirmations::store);
                    route.post("/feed-address", admin::feed_addresses::store);
                    route.get("/services", admin::services::index);
                    route.get("/services/create", admin::services::create);
                    route.post("/services", admin::services::store);
                    route.get("/services/{service}/edit", admin::services::edit);
                    route.put("/services/{service}", admin::services::update);
                    route.delete("/services/{service}", admin::services::destroy);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage bookings")]
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<BookingsConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

impl AccountHooks for Bookings {
    /// Bookings made with the person's account or email address, on every site.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let bookings = of(user).await?;
            if bookings.is_empty() {
                return Ok(None);
            }
            Ok(Some(json!(
                bookings
                    .iter()
                    .map(|booking| json!({
                        "service_id": booking.service_id,
                        "starts_at": booking.starts_at.to_string(),
                        "ends_at": booking.ends_at.to_string(),
                        "name": booking.name,
                        "email": booking.email,
                        "status": booking.status,
                        "notes": booking.notes,
                        "phone": booking.phone,
                        "created_at": booking.created_at.to_string(),
                    }))
                    .collect::<Vec<_>>()
            )))
        })
    }

    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            for booking in of(user).await? {
                booking.delete().await?;
            }
            Ok(())
        })
    }
}

impl SeedHooks for Bookings {
    fn demo(&self) -> Task<'_> {
        Box::pin(demo::demo())
    }
}

async fn of(user: &User) -> laravel::Result<Vec<Booking>> {
    let email = user.email.to_lowercase();
    Booking::query()
        .filter(Booking::user_id.eq(user.id) | Booking::email.eq(email.as_str()))
        .get()
        .await
}

#[tasks::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    if !config.section::<BookingsConfig>().enabled {
        return;
    }
    schedule
        .command("bookings:send-reminders")
        .cron("10 * * * *")
        .on_one_runner()
        .without_overlapping();
}
