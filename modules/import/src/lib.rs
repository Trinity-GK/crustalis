//! Importing pages, posts and media from a WordPress export or a folder of Markdown files
//! (docs/importing.md): Admin → Import for staff with `import.content`, `import:wordpress` on the
//! command line, and permanent redirects from imported content's old addresses.
//! Off with `IMPORT_ENABLED=false`, removed with `npm run module:remove import`.

pub mod admin;
pub mod console;
pub mod importing;
pub mod models;
pub mod redirects;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::MiddlewareGroup;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::Permission;
use cms_kernel::modules::Module;
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Import = Import;

pub struct Import;

/// Staff need this for Admin → Import. It was `content.import` in the core; a migration renamed it
/// in every role, so grants carry over.
pub const IMPORT: Permission = Permission::Module("import.content");

#[derive(Debug, Clone, Section)]
pub struct ImportConfig {
    /// Whether Admin → Import is served and imported content's old addresses redirect.
    #[env("IMPORT_ENABLED", default = true)]
    pub enabled: bool,
}

pub fn enabled() -> bool {
    laravel::config().section::<ImportConfig>().enabled
}

impl Module for Import {
    fn name(&self) -> &'static str {
        "import"
    }

    /// Another site's import answers 404, even by its id.
    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        &[cms_kernel::support::sites::Scoped::Site(
            "content_import",
            "content_imports",
        )]
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ImportConfig>().enabled
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            route
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(IMPORT),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/admin/imports", admin::content_imports::index);
                    route
                        .post("/admin/imports", admin::content_imports::store)
                        .middleware(Throttle::per_minute(10).bucket("imports"));
                    route.get("/admin/imports/{content_import}", admin::content_imports::show);
                    route.post("/admin/imports/{content_import}/run", admin::content_import_runs::store);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(IMPORT, "Import pages and posts from WordPress or Markdown")]
    }

    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new().with(redirects::imported_redirects)
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": enabled() })),
            Bundle::Site => None,
        }
    }
}
