//! People's accounts: signing up, resetting a forgotten password, the profile, password, sessions
//! and "Your data" pages, the user and role screens under Admin → Users and Admin → Roles, resetting
//! someone's two-factor, their roles on each site, and staff viewing the site as a customer. The
//! kernel keeps `User`, `Role`, the permissions and what every way of signing in needs (`/login`,
//! the two-factor challenge and setup, email verification, password confirmation and whether a
//! session is an impersonation), so a site without this module still signs people in.
//!
//! It has no switch: the framework finds its pages in every installed crate and refuses to start
//! when their routes are missing. Remove it with `npm run module:remove accounts`.

pub mod admin;
pub mod breached_passwords;
pub mod impersonations;
pub mod mail;
pub mod password_reset_links;
pub mod password_resets;
pub mod registrations;
pub mod settings;

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{
    forbid_while_impersonating, password_guesses, require_password, require_permission, require_staff_two_factor,
    require_verified_email,
};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{DashboardHooks, Extensions, LinkFuture, Module, Tile, TilesFuture};

pub static MODULE: Accounts = Accounts;

pub struct Accounts;

impl Module for Accounts {
    fn name(&self) -> &'static str {
        "accounts"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn DashboardHooks>(self);
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        public_routes(route, role);
        settings_routes(route);

        if role.serves_site() {
            route
                .get("/impersonate/{token}", impersonations::show)
                .middleware(Throttle::per_minute(10).bucket("impersonate"));
            route
                .post("/impersonate/stop", impersonations::destroy)
                .middleware(Authenticate);
        }

        if role.serves_admin() {
            admin_routes(route);
        }
    }
}

impl DashboardHooks for Accounts {
    fn overview_tiles<'a>(&'a self, user: &'a User) -> TilesFuture<'a> {
        Box::pin(async move {
            Ok(vec![Tile {
                label: "Users",
                value: User::query().count().await?,
                icon: "i-lucide-users",
                to: user
                    .can_do(Permission::UsersManage)
                    .await?
                    .then(|| "/admin/users".to_owned()),
            }])
        })
    }

    fn activity_link<'a>(&'a self, subject_type: &'a str, id: u64, user: &'a User) -> LinkFuture<'a> {
        Box::pin(async move {
            Ok(match subject_type {
                "user" if user.can_do(Permission::UsersManage).await? => Some(format!("/admin/users/{id}/edit")),
                "role" if user.can_do(Permission::RolesManage).await? => Some(format!("/admin/roles/{id}/edit")),
                _ => None,
            })
        })
    }
}

/// Signing up (on the site only) and resetting a forgotten password, for guests.
fn public_routes(route: &mut Router, role: AppRole) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        if role.serves_site() {
            route.get("/register", registrations::create);
            route
                .post("/register", registrations::store)
                .middleware(Throttle::per_hour(10).bucket("register"));
        }

        route.get("/forgot-password", password_reset_links::create);
        route
            .post("/forgot-password", password_reset_links::store)
            .middleware(Throttle::per_minute(3).bucket("password-reset-links"));

        route.get("/reset-password/{token}", password_resets::create);
        route
            .post("/reset-password", password_resets::store)
            .middleware(Throttle::per_minute(5).bucket("password-resets"));
    });
}

/// The person's own account pages, on both services, never while staff view the site as them.
fn settings_routes(route: &mut Router) {
    use settings::{account, account_choices, account_exports, browser_sessions, password, profile};

    route
        .middleware((Authenticate, forbid_while_impersonating))
        .group(|route| {
            route.get("/settings/profile", profile::edit);
            route
                .put("/settings/profile", profile::update)
                .middleware((Throttle::per_minute(6).bucket("profile"), password_guesses()));
            route
                .put("/settings/account-choices", account_choices::update)
                .middleware(Throttle::per_minute(10).bucket("account-choices"));
            route.get("/settings/password", password::edit);
            route
                .put("/settings/password", password::update)
                .middleware((Throttle::per_minute(6).bucket("password"), password_guesses()));

            // The export downloads a file: asked here, the password confirmation can't land a
            // background (Inertia) visit on it.
            route
                .get("/settings/account", account::show)
                .middleware(require_password);
            route
                .get("/settings/account/export", account_exports::show)
                .middleware((require_password, Throttle::per_minute(3).bucket("account-export")));
            route
                .delete("/settings/account", account::destroy)
                .middleware((Throttle::per_minute(6).bucket("account-delete"), password_guesses()));

            route.get("/settings/sessions", browser_sessions::index);
            route
                .delete("/settings/sessions", browser_sessions::destroy_others)
                .middleware((Throttle::per_minute(6).bucket("sessions"), password_guesses()));
            route
                .delete("/settings/sessions/{id}", browser_sessions::destroy)
                .middleware(require_password);
        });
}

/// The same guards as the kernel's admin pages. The forms whose saving asks for the password ask
/// when they open, so nothing typed is lost on the way to /confirm-password.
fn admin_routes(route: &mut Router) {
    route
        .prefix("/admin")
        .middleware((
            Authenticate,
            require_permission(Permission::AdminAccess),
            require_verified_email,
            require_staff_two_factor,
        ))
        .group(|route| {
            route
                .middleware(require_permission(Permission::UsersManage))
                .group(|route| {
                    route.get("/users", admin::users::index);
                    route
                        .get("/users/create", admin::users::create)
                        .middleware(require_password);
                    route
                        .post("/users", admin::users::store)
                        .middleware((require_password, precognitive));
                    route
                        .get("/users/{user}/edit", admin::users::edit)
                        .middleware(require_password);
                    route
                        .put("/users/{user}", admin::users::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/users/{user}", admin::users::destroy)
                        .middleware(require_password);
                    route
                        .put("/users/{user}/site-roles", admin::user_site_roles::update)
                        .middleware(require_password);
                    route
                        .delete("/users/{user}/two-factor", admin::two_factor_resets::destroy)
                        .middleware(require_password);
                    route
                        .post("/users/{user}/impersonate", impersonations::store)
                        .middleware(require_password);
                });

            route
                .middleware(require_permission(Permission::RolesManage))
                .group(|route| {
                    route.get("/roles", admin::roles::index);
                    route
                        .get("/roles/create", admin::roles::create)
                        .middleware(require_password);
                    route
                        .post("/roles", admin::roles::store)
                        .middleware((require_password, precognitive));
                    route
                        .get("/roles/{role}/edit", admin::roles::edit)
                        .middleware(require_password);
                    route
                        .put("/roles/{role}", admin::roles::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/roles/{role}", admin::roles::destroy)
                        .middleware(require_password);
                });
        });
}
