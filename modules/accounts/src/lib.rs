//! People's accounts: the user and role screens under Admin → Users and Admin → Roles, resetting
//! someone's two-factor, their roles on each site, and staff viewing the site as a customer. The
//! kernel keeps `User`, `Role`, the permissions and what every way of signing in needs (`/login`,
//! the two-factor challenge and setup, email verification, password confirmation and whether a
//! session is an impersonation), so a site without this module still signs people in.
//!
//! It has no switch: the framework finds its pages in every installed crate and refuses to start
//! when their routes are missing. Remove it with `npm run module:remove accounts`.

pub mod admin;
pub mod impersonations;

use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{
    require_password, require_permission, require_staff_two_factor, require_verified_email,
};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{LinkFuture, Module, Tile, TilesFuture};

pub static MODULE: Accounts = Accounts;

pub struct Accounts;

impl Module for Accounts {
    fn name(&self) -> &'static str {
        "accounts"
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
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
