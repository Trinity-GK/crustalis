//! The content calendar (docs/content.md#content-calendar): Admin → Calendar shows scheduled and
//! published pages and entries by day, and publishers reschedule by dragging. It shows each user
//! only the content types they may see, so it has no permission of its own.
//! Off with `CALENDAR_ENABLED=false`, removed with `npm run module:remove calendar`.

pub mod admin;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::Permission;
use cms_kernel::modules::Module;
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Calendar = Calendar;

pub struct Calendar;

#[derive(Debug, Clone, Section)]
pub struct CalendarConfig {
    /// Whether Admin → Calendar is served.
    #[env("CALENDAR_ENABLED", default = true)]
    pub enabled: bool,
}

pub fn enabled() -> bool {
    laravel::config().section::<CalendarConfig>().enabled
}

impl Module for Calendar {
    fn name(&self) -> &'static str {
        "calendar"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<CalendarConfig>().enabled
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            // The core's admin guards; each handler checks the content type's own permission.
            route
                .prefix("/admin/calendar")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::calendar::index);
                    route.put("/{page}", admin::schedules::update);
                });
        }
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": enabled() })),
            Bundle::Site => None,
        }
    }
}
