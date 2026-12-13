//! Any admin list as a CSV or Excel download, like Laravel Excel: modules offer their lists with
//! `Module::exports` (cms_kernel::modules::exports), each following the list's own filters and
//! permission, and this module writes the file, records it in the audit log and puts an Export
//! button on those lists. It offers the core's audit log itself. Off with `EXPORTS_ENABLED=false`,
//! removed with `npm run module:remove exports`.

pub mod audit;
pub mod downloads;
pub mod writer;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::exports::{self, Export};
use cms_kernel::modules::{Module, SectionFuture};
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Exports = Exports;

pub struct Exports;

#[derive(Debug, Clone, Section)]
pub struct ExportsConfig {
    /// Whether staff can download lists.
    #[env("EXPORTS_ENABLED", default = true)]
    pub enabled: bool,
}

const EXPORTS: &[Export] = &[Export {
    key: "audit-log",
    label: "Audit log",
    permission: Permission::AuditView,
    table: |request, _user| Box::pin(audit::table(request)),
}];

impl Module for Exports {
    fn name(&self) -> &'static str {
        "exports"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ExportsConfig>().enabled
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            route
                .prefix("/admin/exports")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_verified_email,
                    require_staff_two_factor,
                    Throttle::per_minute(10).bucket("exports"),
                ))
                .group(|route| {
                    route.get("/{key}", downloads::show);
                });
        }
    }

    fn exports(&self) -> &'static [Export] {
        EXPORTS
    }

    /// The lists `user` may download, for the Export buttons.
    fn props_for<'a>(&'a self, bundle: Bundle, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            if bundle != Bundle::Admin {
                return Ok(None);
            }
            let mut lists = Vec::new();
            for (_, export) in exports::all() {
                if user.can_do(export.permission).await? {
                    lists.push(export.key);
                }
            }
            Ok(Some(json!({ "lists": lists })))
        })
    }
}
