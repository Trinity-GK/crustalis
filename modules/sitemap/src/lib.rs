//! The sitemap: `/sitemap.xml` lists every page the running modules serve to visitors
//! (`Module::public_pages`), and staff choose under Admin → Settings → Sitemap which pages and
//! groups to leave out and which addresses to add. Modules only describe their pages; this module
//! gathers them. Off with `SITEMAP_ENABLED=false`, removed with `npm run module:remove sitemap`.

pub mod admin;
pub mod choices;
pub mod sitemap;
mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::Permission;
use cms_kernel::modules::Module;
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Sitemap = Sitemap;

pub struct Sitemap;

/// Staff need this to choose what the sitemap lists; grant it in Admin → Roles (admins hold it
/// already).
pub const MANAGE: Permission = Permission::Module("sitemap.manage");

#[derive(Debug, Clone, Section)]
pub struct SitemapConfig {
    /// Whether the site serves `/sitemap.xml`.
    #[env("SITEMAP_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Sitemap {
    fn name(&self) -> &'static str {
        "sitemap"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<SitemapConfig>().enabled
    }

    /// The sitemap changes only with the pages and choices it's built from.
    fn cacheable_routes(&self) -> Vec<String> {
        vec!["/sitemap.xml".to_owned()]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/sitemap.xml", sitemap::show);
        }
        if role.serves_admin() {
            route
                .prefix("/admin/sitemap")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.put("/", admin::update);
                });
        }
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Choose what the sitemap lists")]
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<SitemapConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}
