//! Redirects staff add by hand and the 404 log they're made from. Web middleware (`not_found`)
//! looks at what nothing else answered: a redirect for the path sends the visitor on, otherwise
//! the 404 is counted. Staff with `redirects.manage` manage both under Admin → Redirects and
//! Admin → 404 log; `redirects:prune` drops 404s not seen for 30 days.
//! Off with `REDIRECTS_ENABLED=false`, removed with `npm run module:remove redirects`.

pub mod admin;
pub mod exports;
pub mod models;
pub mod not_found;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::console::{Console, command};
use laravel::http::MiddlewareGroup;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::modules::Module;
use cms_kernel::modules::exports::Export;
use cms_kernel::support::i18n::Bundle;

use crate::models::NotFoundPath;

pub static MODULE: Redirects = Redirects;

pub struct Redirects;

/// Staff need this for both screens. The key is the one the kernel used before the module existed,
/// so roles keep their grants.
pub const MANAGE: Permission = Permission::Module("redirects.manage");

#[derive(Debug, Clone, Section)]
pub struct RedirectsConfig {
    /// Whether redirects apply, 404s are counted and the admin screens are served.
    #[env("REDIRECTS_ENABLED", default = true)]
    pub enabled: bool,
}

/// Whether the module is on (its middleware runs for every installed module and checks this).
pub fn enabled() -> bool {
    laravel::config().section::<RedirectsConfig>().enabled
}

impl Module for Redirects {
    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        use cms_kernel::support::sites::Scoped;
        &[
            Scoped::Site("site_redirect", "redirects"),
            Scoped::Site("not_found_path", "not_found_paths"),
        ]
    }

    fn name(&self) -> &'static str {
        "redirects"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<RedirectsConfig>().enabled
    }

    /// Addresses visitors found missing are logged for the admin.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["not_found_paths"]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn exports(&self) -> &'static [Export] {
        &[Export {
            key: "redirects",
            label: "Redirects",
            permission: MANAGE,
            table: |request, _user| Box::pin(exports::table(request)),
        }]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            route
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/admin/redirects", admin::redirects::index);
                    route.get("/admin/redirects/create", admin::redirects::create);
                    route
                        .post("/admin/redirects", admin::redirects::store)
                        .middleware(precognitive);
                    route.get("/admin/redirects/{site_redirect}/edit", admin::redirects::edit);
                    route
                        .put("/admin/redirects/{site_redirect}", admin::redirects::update)
                        .middleware(precognitive);
                    route.delete("/admin/redirects/{site_redirect}", admin::redirects::destroy);
                    route.get("/admin/not-found", admin::not_found_paths::index);
                    route.delete("/admin/not-found/{not_found_path}", admin::not_found_paths::destroy);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage redirects and the 404 log")]
    }

    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new().with(not_found::redirect_or_log_not_found)
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entries.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": enabled() })),
            Bundle::Site => None,
        }
    }
}

/// Deletes 404s not seen for 30 days (scheduled with the kernel's `cms:prune`, at `SCHEDULE_PRUNE`).
#[command("redirects:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let paths = NotFoundPath::prune().await?;

    console.info(format!("Deleted {paths} old 404 path(s)."));

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    if !config.section::<RedirectsConfig>().enabled {
        return;
    }
    let times = config.section::<ScheduleConfig>();
    if let Some(expression) = ScheduleConfig::when(&times.prune) {
        schedule
            .command("redirects:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
