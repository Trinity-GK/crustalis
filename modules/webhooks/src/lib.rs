//! Outgoing webhooks (docs/content.md#webhooks): page and entry changes POSTed as signed JSON to the
//! addresses staff with `settings.manage` add under Admin → Webhooks, from the queue.
//! Off with `WEBHOOKS_ENABLED=false`, removed with `npm run module:remove webhooks`.

pub mod admin;
pub mod delivery;
pub mod listeners;
pub mod models;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{
    require_password, require_permission, require_staff_two_factor, require_verified_email,
};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::modules::Module;
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Webhooks = Webhooks;

pub struct Webhooks;

#[derive(Debug, Clone, Section)]
pub struct WebhooksConfig {
    /// Whether Admin → Webhooks is served and changes are sent.
    #[env("WEBHOOKS_ENABLED", default = true)]
    pub enabled: bool,
}

pub fn enabled() -> bool {
    laravel::config().section::<WebhooksConfig>().enabled
}

impl Module for Webhooks {
    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        &[cms_kernel::support::sites::Scoped::Site("webhook", "webhooks")]
    }

    fn name(&self) -> &'static str {
        "webhooks"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<WebhooksConfig>().enabled
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            // Settings staff manage them, as before they were a module.
            route
                .prefix("/admin/webhooks")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(Permission::SettingsManage),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::webhooks::index);
                    route
                        .get("/create", admin::webhooks::create)
                        .middleware(require_password);
                    route
                        .post("/", admin::webhooks::store)
                        .middleware((require_password, precognitive));
                    route
                        .get("/{webhook}/edit", admin::webhooks::edit)
                        .middleware(require_password);
                    route
                        .put("/{webhook}", admin::webhooks::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/{webhook}", admin::webhooks::destroy)
                        .middleware(require_password);
                    route
                        .post("/{webhook}/ping", admin::webhook_pings::store)
                        .middleware(Throttle::per_minute(6).bucket("webhook-pings"));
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
