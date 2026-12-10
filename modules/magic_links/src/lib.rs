//! Signing in with a one-time link by email: `/login/link` asks for an address, the email's link
//! shows a button, and the button signs in. Offered on the site's and the admin's login pages
//! (`resources/js/*/LoginOption.vue`). Off with `MAGIC_LINKS_ENABLED=false`, removed with
//! `npm run module:remove magic_links`.

pub mod links;
pub mod logins;
pub mod mail;

use laravel::auth::RedirectIfAuthenticated;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::modules::Module;
use cms_kernel::support::i18n::Bundle;

pub static MODULE: MagicLinks = MagicLinks;

pub struct MagicLinks;

#[derive(Debug, Clone, Section)]
pub struct MagicLinksConfig {
    /// Whether people may ask for a one-time sign-in link by email instead of typing their password.
    #[env("MAGIC_LINKS_ENABLED", default = true)]
    pub enabled: bool,
}

pub fn enabled() -> bool {
    laravel::config().section::<MagicLinksConfig>().enabled
}

impl Module for MagicLinks {
    fn name(&self) -> &'static str {
        "magic_links"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<MagicLinksConfig>().enabled
    }

    fn routes(&self, route: &mut Router, _role: AppRole) {
        route.middleware(RedirectIfAuthenticated).group(|route| {
            route.get("/login/link", links::create);
            route
                .post("/login/link", links::store)
                .middleware(Throttle::per_minute(3).bucket("magic-links"));
            route
                .middleware(Throttle::per_minute(10).bucket("magic-link-logins"))
                .group(|route| {
                    route.get("/login/link/{token}", logins::show);
                    route.post("/login/link/{token}", logins::store);
                });
        });
    }

    /// Tells the login pages' option (`LoginOption.vue`) to show.
    fn props(&self, _bundle: Bundle) -> Option<serde_json::Value> {
        enabled().then(|| json!({ "enabled": true }))
    }
}
