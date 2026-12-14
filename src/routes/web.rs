use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::config::cms::AppRole;
use crate::http::handlers::{
    admin, dashboard, email_verifications, health, locales, password_confirmations, recovery_codes, sessions,
    two_factor, two_factor_challenges, two_factor_confirmations,
};
use crate::http::middleware::{
    forbid_while_impersonating, password_guesses, require_password, require_permission, require_permission_everywhere,
    require_staff_two_factor, require_verified_email,
};
use crate::http::precognition::precognitive;
use crate::models::Permission;

/// The site and admin services share accounts, sign-in and settings; each registers only its own
/// pages, so the public container has no admin routes at all (and the reverse).
pub fn routes(route: &mut Router, role: AppRole, modules: &[&'static dyn crate::modules::Module]) {
    route
        .get("/health", health::show)
        .middleware(Throttle::per_minute(60).bucket("health"))
        .without_middleware::<PreventRequestForgery>();
    route.put("/locale", locales::update);

    if role.serves_site() {
        site(route);
    } else {
        route.get("/", async || Redirect::to("/admin"));
    }

    sign_in(route);
    account(route);

    if role.serves_admin() {
        admin(route);
    } else if role.answers_admin() {
        crate::admin::routes(route);
    }

    crate::modules::routes(route, role, modules);
}

// The kernel serves no public pages of its own: modules add them (pages, accounts' impersonation).
#[allow(unused_variables)]
fn site(route: &mut Router) {
    // `npm run make:page` adds public pages above this line.
}

fn sign_in(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route
            .post("/login", sessions::store)
            .middleware(Throttle::per_minute(10).bucket("login"));

        route.get("/two-factor-challenge", two_factor_challenges::create);
        route
            .post("/two-factor-challenge", two_factor_challenges::store)
            .middleware(Throttle::per_minute(10).bucket("two-factor-challenge"));
    });
}

/// What every signed-in person needs whatever modules are installed: signing out, email
/// verification, confirming the password and two-factor setup (which staff are sent to). The rest of
/// account settings is the accounts module's.
fn account(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);
        route
            .get("/dashboard", dashboard::show)
            .middleware(require_verified_email);

        route.get("/verify-email", email_verifications::create);
        route
            .post("/verify-email", email_verifications::store)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", email_verifications::show)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));

        route.get("/confirm-password", password_confirmations::create);
        route
            .post("/confirm-password", password_confirmations::store)
            .middleware((Throttle::per_minute(6).bucket("confirm-password"), password_guesses()));

        route
            .middleware((
                forbid_while_impersonating,
                Throttle::per_minute(10).bucket("two-factor-settings"),
            ))
            .group(|route| {
                route.get("/settings/two-factor", two_factor::show);
                route
                    .post("/settings/two-factor", two_factor::store)
                    .middleware(password_guesses());
                route
                    .delete("/settings/two-factor", two_factor::destroy)
                    .middleware(password_guesses());
                route.post("/settings/two-factor/confirmation", two_factor_confirmations::store);
                route.post("/settings/two-factor/recovery-codes", recovery_codes::store);
            });
    });
}

fn admin(route: &mut Router) {
    route
        .prefix("/admin")
        .middleware((
            Authenticate,
            require_permission(Permission::AdminAccess),
            require_verified_email,
            require_staff_two_factor,
        ))
        .group(|route| {
            route.get("/", admin::dashboard::show);
            route.put("/current-site", admin::current_site::update);

            route
                .middleware(require_permission(Permission::SettingsManage))
                .group(|route| {
                    route.get("/settings", admin::settings::edit);
                    route.put("/settings", admin::settings::update).middleware(precognitive);
                    route.get("/settings/modules/{module}", admin::module_settings::edit);
                    route.put("/settings/modules/{module}", admin::module_settings::update);
                });

            // One mail provider sends for every site, so it takes the permission on every site.
            route
                .middleware(require_permission_everywhere(Permission::SettingsManage))
                .group(|route| {
                    route
                        .get("/settings/email", admin::mail_settings::edit)
                        .middleware(require_password);
                    route
                        .put("/settings/email", admin::mail_settings::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/settings/email", admin::mail_settings::destroy)
                        .middleware(require_password);
                    route
                        .post("/settings/email/backups", admin::mail_backups::store)
                        .middleware((require_password, precognitive));
                    route
                        .put("/settings/email/backups/{mail_setting}", admin::mail_backups::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/settings/email/backups/{mail_setting}", admin::mail_backups::destroy)
                        .middleware(require_password);
                    route
                        .get("/settings/email/domain-check", admin::mail_domain_checks::show)
                        .middleware(Throttle::per_minute(20).bucket("mail-domain-check"));
                    route
                        .post("/settings/email/test", admin::mail_tests::store)
                        .middleware((require_password, Throttle::per_minute(5).bucket("mail-test")));
                });

            route
                .get("/audit", admin::audit_logs::index)
                .middleware(require_permission(Permission::AuditView));

            // Admins only; the handlers check.
            route.get("/sites", admin::sites::index);
            route
                .get("/sites/create", admin::sites::create)
                .middleware(require_password);
            route
                .post("/sites", admin::sites::store)
                .middleware((require_password, precognitive));
            route
                .get("/sites/{site}/edit", admin::sites::edit)
                .middleware(require_password);
            route
                .put("/sites/{site}", admin::sites::update)
                .middleware((require_password, precognitive));

            // Failed jobs and backups are the whole installation's, every site's data included.
            route
                .middleware(require_permission_everywhere(Permission::SystemManage))
                .group(|route| {
                    route.get("/system", admin::system::show).middleware(require_password);
                    route.get("/modules", admin::modules::index);
                    route.post("/system/jobs/{job}/retry", admin::system::retry);
                    route
                        .post("/system/update-checks", admin::update_checks::store)
                        .middleware(Throttle::per_minute(5).bucket("update-checks"));
                    route.delete("/system/jobs/{job}", admin::system::forget);
                    route
                        .post("/system/backups", admin::system::backup)
                        .middleware((require_password, Throttle::per_minute(2).bucket("backups")));
                    route
                        .get("/system/backups/{name}", admin::system::download)
                        .middleware(require_password);
                });

            // `npm run make:page -- admin/…` adds admin pages above this line.
        });
}
