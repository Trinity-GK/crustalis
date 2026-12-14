//! The admin panel: the overview, site settings and each module's settings, email delivery, sites,
//! the audit log, and the system and modules screens. Every module's admin screens sit under its
//! `/admin` routes and register only when it's installed (`AppRole::serves_admin`); without it the
//! admin service refuses to start, and a site that serves both shows no admin at all.
//!
//! The kernel keeps what these screens show and change: settings, sites, the audit log, mail
//! providers, backups and the module registry. A site can replace this panel with its own
//! (`cms_kernel::admin::replace`). It has no switch: remove it with `npm run module:remove admin`.

pub mod audit_logs;
pub mod current_site;
pub mod dashboard;
pub mod mail_backups;
pub mod mail_domain_checks;
pub mod mail_settings;
pub mod mail_tests;
pub mod module_settings;
pub mod modules;
pub mod settings;
pub mod sites;
pub mod system;
pub mod update_checks;

use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{
    require_password, require_permission, require_permission_everywhere, require_staff_two_factor,
    require_verified_email,
};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::modules::Module;

pub static MODULE: Admin = Admin;

pub struct Admin;

impl Module for Admin {
    fn name(&self) -> &'static str {
        "admin"
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            screens(route);
        }
    }
}

/// The panel's own screens, behind the guards every admin page has: signed in, `admin.access`, a
/// confirmed email and, for staff, two-factor.
fn screens(route: &mut Router) {
    route
        .prefix("/admin")
        .middleware((
            Authenticate,
            require_permission(Permission::AdminAccess),
            require_verified_email,
            require_staff_two_factor,
        ))
        .group(|route| {
            route.get("/", dashboard::show);
            route.put("/current-site", current_site::update);

            route
                .middleware(require_permission(Permission::SettingsManage))
                .group(|route| {
                    route.get("/settings", settings::edit);
                    route.put("/settings", settings::update).middleware(precognitive);
                    route.get("/settings/modules/{module}", module_settings::edit);
                    route.put("/settings/modules/{module}", module_settings::update);
                });

            // One mail provider sends for every site, so it takes the permission on every site.
            route
                .middleware(require_permission_everywhere(Permission::SettingsManage))
                .group(|route| {
                    route
                        .get("/settings/email", mail_settings::edit)
                        .middleware(require_password);
                    route
                        .put("/settings/email", mail_settings::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/settings/email", mail_settings::destroy)
                        .middleware(require_password);
                    route
                        .post("/settings/email/backups", mail_backups::store)
                        .middleware((require_password, precognitive));
                    route
                        .put("/settings/email/backups/{mail_setting}", mail_backups::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/settings/email/backups/{mail_setting}", mail_backups::destroy)
                        .middleware(require_password);
                    route
                        .get("/settings/email/domain-check", mail_domain_checks::show)
                        .middleware(Throttle::per_minute(20).bucket("mail-domain-check"));
                    route
                        .post("/settings/email/test", mail_tests::store)
                        .middleware((require_password, Throttle::per_minute(5).bucket("mail-test")));
                });

            route
                .get("/audit", audit_logs::index)
                .middleware(require_permission(Permission::AuditView));

            // Admins only; the handlers check.
            route.get("/sites", sites::index);
            route.get("/sites/create", sites::create).middleware(require_password);
            route
                .post("/sites", sites::store)
                .middleware((require_password, precognitive));
            route
                .get("/sites/{site}/edit", sites::edit)
                .middleware(require_password);
            route
                .put("/sites/{site}", sites::update)
                .middleware((require_password, precognitive));

            // Failed jobs and backups are the whole installation's, every site's data included.
            route
                .middleware(require_permission_everywhere(Permission::SystemManage))
                .group(|route| {
                    route.get("/system", system::show).middleware(require_password);
                    route.get("/modules", modules::index);
                    route.post("/system/jobs/{job}/retry", system::retry);
                    route
                        .post("/system/update-checks", update_checks::store)
                        .middleware(Throttle::per_minute(5).bucket("update-checks"));
                    route.delete("/system/jobs/{job}", system::forget);
                    route
                        .post("/system/backups", system::backup)
                        .middleware((require_password, Throttle::per_minute(2).bucket("backups")));
                    route
                        .get("/system/backups/{name}", system::download)
                        .middleware(require_password);
                });
        });
}
