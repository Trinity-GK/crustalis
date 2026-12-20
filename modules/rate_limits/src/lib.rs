//! Limits staff set on how often each visitor may ask for an address on the site, on top of the
//! ones the code sets on sign-in, forms and the like. Staff with `rate_limits.manage` add them under
//! Admin → Settings → Rate limits; web middleware (`limits`) applies them to every request.
//! Off with `RATE_LIMITS_ENABLED=false`, removed with `npm run module:remove rate_limits`.

pub mod admin;
pub mod limits;
pub mod models;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::MiddlewareGroup;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::modules::{Extensions, Module, SeedHooks};
use cms_kernel::support::i18n::Bundle;

pub static MODULE: RateLimits = RateLimits;

pub struct RateLimits;

/// Staff need this for the module's admin pages; grant it in Admin → Roles (admins hold it already).
pub const MANAGE: Permission = Permission::Module("rate_limits.manage");

#[derive(Debug, Clone, Section)]
pub struct RateLimitsConfig {
    /// Whether the limits apply and their screen is served.
    #[env("RATE_LIMITS_ENABLED", default = true)]
    pub enabled: bool,
}

/// Whether the module is on (its middleware runs for every installed module and checks this).
pub fn enabled() -> bool {
    laravel::config().section::<RateLimitsConfig>().enabled
}

impl Module for RateLimits {
    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        &[cms_kernel::support::sites::Scoped::Site("rate_limit", "rate_limits")]
    }

    fn configure(&self, config: &mut Config) {
        config.set(limits::Rules::default());
    }

    fn name(&self) -> &'static str {
        "rate_limits"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn SeedHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<RateLimitsConfig>().enabled
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            // The same guards as the core's admin pages, plus the module's own permission.
            route
                .prefix("/admin/rate-limits")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.get("/create", admin::create);
                    route.post("/", admin::store).middleware(precognitive);
                    route.get("/{rate_limit}/edit", admin::edit);
                    route.put("/{rate_limit}", admin::update).middleware(precognitive);
                    route.delete("/{rate_limit}", admin::destroy);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage rate limits")]
    }

    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new().with(limits::limit_requests)
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": enabled() })),
            Bundle::Site => None,
        }
    }
}

impl SeedHooks for RateLimits {
    /// Two generous limits, so the screen shows what limits look like.
    fn showcase(&self) -> cms_kernel::modules::Task<'_> {
        Box::pin(async move {
            create!(models::RateLimit {
                path: "/search",
                method: "get",
                max_requests: 120i64,
                per: "minute",
                note: Some("Search is the costliest page to answer.".to_owned()),
            })
            .await?;
            create!(models::RateLimit {
                path: "/contact",
                method: "post",
                max_requests: 20i64,
                per: "hour",
            })
            .await?;
            Ok(())
        })
    }
}
