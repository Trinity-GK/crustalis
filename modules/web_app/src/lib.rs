//! The site as an installable web app (docs/users-and-security.md): a manifest, icons drawn from the
//! site name, and a service worker that shows `/offline` when a page can't be reached.
//! Off with `WEB_APP_ENABLED=false`, removed with `npm run module:remove web_app`.

pub mod handlers;

use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::modules::Module;
use cms_kernel::support::i18n::Bundle;

pub static MODULE: WebApp = WebApp;

pub struct WebApp;

#[derive(Debug, Clone, Section)]
pub struct WebAppConfig {
    /// Whether the site offers itself as an installable app, with an offline page.
    #[env("WEB_APP_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for WebApp {
    fn name(&self) -> &'static str {
        "web_app"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<WebAppConfig>().enabled
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/manifest.webmanifest", handlers::manifest);
            route
                .get("/icons/{icon}", handlers::icon)
                .middleware(Throttle::per_minute(60).bucket("og-images"));
            route.get("/sw.js", handlers::service_worker);
            route.get("/offline", handlers::offline);
        }
    }

    /// The manifest, and the site's app colour and home-screen icon. The site registers the worker
    /// only when the manifest is linked.
    fn head(&self, bundle: Bundle) -> &'static str {
        match bundle {
            Bundle::Site => concat!(
                r#"<link rel="manifest" href="/manifest.webmanifest">"#,
                r##"<meta name="theme-color" content="#0f172a">"##,
                r#"<link rel="apple-touch-icon" href="/icons/app-180.png">"#,
            ),
            Bundle::Admin => "",
        }
    }
}
