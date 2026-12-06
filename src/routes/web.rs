use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::config::cms::AppRole;
use crate::http::handlers::{
    admin, dashboard, home, pages, password, password_reset_links, password_resets, profile, recovery_codes,
    registrations, sessions, two_factor, two_factor_challenges, two_factor_confirmations,
};
use crate::http::middleware::{require_role, require_staff_two_factor};
use crate::http::precognition::precognitive;
use crate::models::Role;

/// The site and admin services share accounts, sign-in and settings; each registers only its own
/// pages, so the public container has no admin routes at all (and the reverse).
pub fn routes(route: &mut Router, role: AppRole) {
    if role.serves_site() {
        site(route);
    } else {
        route.get("/", async || Redirect::to("/admin"));
    }

    sign_in(route, role);
    account(route);

    if role.serves_admin() {
        admin(route);
    }

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

fn site(route: &mut Router) {
    route.get("/", home::show);
    route.get("/pages/{page:slug}", pages::show);
}

fn sign_in(route: &mut Router, role: AppRole) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route
            .post("/login", sessions::store)
            .middleware(Throttle::per_minute(10).bucket("login"));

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

        route.get("/two-factor-challenge", two_factor_challenges::create);
        route
            .post("/two-factor-challenge", two_factor_challenges::store)
            .middleware(Throttle::per_minute(10).bucket("two-factor-challenge"));
    });
}

fn account(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);
        route.get("/dashboard", dashboard::show);

        route.get("/settings/profile", profile::edit);
        route
            .put("/settings/profile", profile::update)
            .middleware(Throttle::per_minute(6).bucket("profile"));
        route.get("/settings/password", password::edit);
        route
            .put("/settings/password", password::update)
            .middleware(Throttle::per_minute(6).bucket("password"));

        route
            .middleware(Throttle::per_minute(10).bucket("two-factor-settings"))
            .group(|route| {
                route.get("/settings/two-factor", two_factor::show);
                route.post("/settings/two-factor", two_factor::store);
                route.delete("/settings/two-factor", two_factor::destroy);
                route.post("/settings/two-factor/confirmation", two_factor_confirmations::store);
                route.post("/settings/two-factor/recovery-codes", recovery_codes::store);
            });
    });
}

fn admin(route: &mut Router) {
    route
        .prefix("/admin")
        .middleware((Authenticate, require_role(Role::Editor), require_staff_two_factor))
        .group(|route| {
            route.get("/", admin::dashboard::show);

            route.get("/pages", admin::pages::index);
            route.get("/pages/create", admin::pages::create);
            route.post("/pages", admin::pages::store).middleware(precognitive);
            route.get("/pages/{page}/edit", admin::pages::edit);
            route
                .put("/pages/{page}", admin::pages::update)
                .middleware(precognitive);
            route.delete("/pages/{page}", admin::pages::destroy);

            route.middleware(require_role(Role::Admin)).group(|route| {
                route.get("/users", admin::users::index);
                route.get("/users/create", admin::users::create);
                route.post("/users", admin::users::store).middleware(precognitive);
                route.get("/users/{user}/edit", admin::users::edit);
                route
                    .put("/users/{user}", admin::users::update)
                    .middleware(precognitive);
                route.delete("/users/{user}", admin::users::destroy);
                route.delete("/users/{user}/two-factor", admin::two_factor_resets::destroy);
            });
        });
}
