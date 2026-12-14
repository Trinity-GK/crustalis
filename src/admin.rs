//! Replacing the built-in admin with your own. Call [`replace`] before the application is
//! configured (in `app/lib.rs`, next to `modules::install`): the kernel's admin screens and every
//! module's (everything they register under `/admin`) are left out, and your routes are mounted at
//! `/admin` instead, behind the same guards: signed in, `admin.access`, a verified email and, for
//! staff, two-factor authentication.
//!
//! The rest stays: sign-in and accounts, the public site, and each module's site routes, API,
//! permissions, settings, content types, scheduled jobs and AI tools. A custom admin reaches them
//! through the kernel's Rust API, the same code the built-in screens and the AI tools use
//! (docs/custom-admin.md lists the entry points).

use std::sync::OnceLock;

use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::config::cms::AppRole;
use crate::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use crate::models::Permission;

static CUSTOM: OnceLock<fn(&mut Router)> = OnceLock::new();

/// Serves `routes` as the admin in place of the built-in one, in every application this process
/// builds. The first call wins, as with `modules::install`.
///
/// ```ignore
/// cms_kernel::admin::replace(|route| {
///     route.get("/", my_admin::dashboard::show);
///     route.get("/pages", my_admin::pages::index);
/// });
/// ```
pub fn replace(routes: fn(&mut Router)) {
    let _ = CUSTOM.set(routes);
}

/// Whether the built-in admin has been replaced.
pub fn is_replaced() -> bool {
    CUSTOM.get().is_some()
}

/// Whether the built-in admin, the admin module, is installed.
pub fn is_built_in() -> bool {
    crate::modules::is_installed("admin")
}

/// Whether there is an admin to send staff to: the admin module, or a custom admin.
pub fn exists() -> bool {
    is_built_in() || is_replaced()
}

/// Why this process can't start, if it serves only the admin (`APP_ROLE=admin`) and has neither the
/// admin module nor a custom admin.
pub fn missing(role: AppRole) -> Option<&'static str> {
    (role == AppRole::Admin && !exists()).then_some(
        "APP_ROLE=admin serves the admin, but there is none: install the admin module \
         (npm run module:add admin) or replace it (cms_kernel::admin::replace)",
    )
}

/// Mounts the custom admin, if there is one, at `/admin` behind the staff guards.
pub(crate) fn routes(route: &mut Router) {
    let Some(routes) = CUSTOM.get().copied() else { return };
    route
        .prefix("/admin")
        .middleware((
            Authenticate,
            require_permission(Permission::AdminAccess),
            require_verified_email,
            require_staff_two_factor,
        ))
        .group(routes);
}
