//! Third-party scripts behind a consent banner: admins list scripts (analytics or marketing) under
//! Admin → Settings → Scripts, visitors choose in the banner, and only the agreed scripts load. The
//! content security policy allows the active scripts' origins. Off with `CONSENT_ENABLED=false` (no
//! scripts, no banner), removed with `npm run module:remove consent`. Its tables are the kernel's, so
//! the scripts and the recorded choices stay either way.

pub mod admin;
pub mod consent;
pub mod models;
pub mod site;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{
    require_password, require_permission, require_staff_two_factor, require_verified_email,
};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::modules::{Csp, Module, SectionFuture};
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Consent = Consent;

pub struct Consent;

#[derive(Debug, Clone, Section)]
pub struct ConsentConfig {
    /// Whether the site loads third-party scripts (after asking) and staff can list them.
    #[env("CONSENT_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Consent {
    fn name(&self) -> &'static str {
        "consent"
    }

    fn site_scoped(&self) -> &'static [cms_kernel::support::sites::Scoped] {
        &[cms_kernel::support::sites::Scoped::Site(
            "third_party_script",
            "third_party_scripts",
        )]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ConsentConfig>().enabled
    }

    /// Each visitor's choice is recorded when they make it; pages don't show it.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["consent_records"]
    }

    fn plain_cookies(&self) -> &'static [&'static str] {
        &["cms_consent"]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route
                .post("/consent", site::store)
                .middleware(Throttle::per_minute(10).bucket("consent"));
        }
        if role.serves_admin() {
            route
                .prefix("/admin/scripts")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(Permission::SettingsManage),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.get("/create", admin::create).middleware(require_password);
                    route
                        .post("/", admin::store)
                        .middleware((require_password, precognitive));
                    route
                        .get("/{third_party_script}/edit", admin::edit)
                        .middleware(require_password);
                    route
                        .put("/{third_party_script}", admin::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/{third_party_script}", admin::destroy)
                        .middleware(require_password);
                });
        }
    }

    /// The active scripts and the version of their list, for the banner; none while there are none.
    fn shared_props<'a>(&'a self, bundle: Bundle, _locale: &'a str) -> SectionFuture<'a> {
        Box::pin(async move {
            match bundle {
                Bundle::Site => Ok(consent::config()
                    .await?
                    .map(|config| serde_json::to_value(consent::SiteConsent::from(config)))
                    .transpose()?),
                // Tells the sidebar (resources/js/admin/nav.ts) the module is on.
                Bundle::Admin => Ok(Some(serde_json::json!({ "enabled": true }))),
            }
        })
    }

    /// The active scripts report to their own origins, often with an image beacon.
    fn csp_now<'a>(&'a self, bundle: Bundle) -> std::pin::Pin<Box<dyn Future<Output = Csp> + Send + 'a>> {
        Box::pin(async move {
            let origins = match bundle {
                Bundle::Site => consent::config()
                    .await
                    .ok()
                    .flatten()
                    .map(|config| config.origins)
                    .unwrap_or_default(),
                Bundle::Admin => Vec::new(),
            };
            Csp {
                img: origins.clone(),
                connect: origins,
                ..Csp::default()
            }
        })
    }
}
