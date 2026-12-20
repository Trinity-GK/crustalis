//! Events on the site, like FullCalendar and iCalendar feeds: an `event` content type with a
//! start, an end, a time zone and weekly or monthly repeats (with dates skipped); `/events` as a
//! list and a month or week grid; `/events.ics` for calendar apps; add-to-calendar links; and
//! sign-ups with a waiting list and a reminder the day before. Off with `EVENTS_ENABLED=false`,
//! removed with `npm run module:remove events`.

pub mod admin;
pub mod calendar;
mod demo;
pub mod events;
pub mod exports;
pub mod mail;
pub mod models;
pub mod pages;
pub mod schedule;
pub mod sign_ups;
pub mod site;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::schedule::{self as tasks, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::Permission;
use cms_kernel::modules::exports::Export;
use cms_kernel::modules::{Extensions, Module, PublicPage, PublicPagesFuture, SeedHooks, Task};
use cms_kernel::support::i18n::{self, Bundle};
use cms_module_pages::hooks::{Block, BlockType, Crumb, PageHooks};
use cms_module_pages::models::{LocalizedPage, Page};
use cms_module_pages::support::content_types::ContentType;

pub use events::EVENT;

pub static MODULE: Events = Events;

pub struct Events;

/// Staff need this for Admin → Events, the sign-ups; the events themselves have the type's five.
pub const MANAGE: Permission = Permission::Module("events.manage");

#[derive(Debug, Clone, Section)]
pub struct EventsConfig {
    /// Whether events, their pages and sign-ups are served.
    #[env("EVENTS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Events {
    fn name(&self) -> &'static str {
        "events"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<EventsConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn SeedHooks>(self);
        extensions.add::<dyn PageHooks>(self);
    }

    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        use cms_kernel::support::sites::Scoped;
        &[Scoped::Site("event_signup", "event_signups")]
    }

    fn public_pages(&self) -> PublicPagesFuture<'_> {
        Box::pin(async { Ok(vec![PublicPage::new("/events", i18n::trans("Events"), "Events")]) })
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/events", site::index);
            route.get("/events.ics", site::feed);
            route.get("/events.json", site::upcoming);
            route
                .post("/event-sign-ups", sign_ups::store)
                .middleware(Throttle::per_minute(10).bucket("event-sign-ups"));
            route.get("/event-sign-ups/{token}", sign_ups::show);
            route
                .delete("/event-sign-ups/{token}", sign_ups::destroy)
                .middleware(Throttle::per_minute(10).bucket("event-sign-ups"));
        }
        if role.serves_admin() {
            route
                .prefix("/admin/events")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.delete("/sign-ups/{id}", admin::destroy);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[
            (MANAGE, "See and cancel event sign-ups"),
            (events::VIEW, "View events"),
            (events::CREATE, "Create events"),
            (events::EDIT, "Edit events"),
            (events::PUBLISH, "Publish events"),
            (events::DELETE, "Delete events"),
        ]
    }

    fn exports(&self) -> &'static [Export] {
        &[Export {
            key: "event-sign-ups",
            label: "Event sign-ups",
            permission: MANAGE,
            table: |request, _user| Box::pin(exports::table(request)),
        }]
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<EventsConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

impl SeedHooks for Events {
    fn demo(&self) -> Task<'_> {
        Box::pin(demo::demo())
    }
}

impl PageHooks for Events {
    fn content_types(&self) -> &'static [ContentType] {
        &[EVENT]
    }

    fn page_section<'a>(&'a self, page: &'a Page) -> cms_kernel::modules::SectionFuture<'a> {
        Box::pin(pages::section(page))
    }

    fn describe_page<'a>(&'a self, page: Option<&'a LocalizedPage>, _trail: &'a [Crumb]) -> Task<'a> {
        Box::pin(async move {
            if let Some(page) = page {
                pages::describe(page);
            }
            Ok(())
        })
    }

    fn blocks(&self) -> &'static [Block] {
        pages::BLOCKS
    }

    fn block_types(&self) -> Vec<BlockType> {
        pages::block_types()
    }
}

#[tasks::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    if !config.section::<EventsConfig>().enabled {
        return;
    }
    schedule
        .command("events:send-reminders")
        .cron("5 * * * *")
        .on_one_runner()
        .without_overlapping();
}
