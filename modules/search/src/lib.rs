//! Site search at `/search?q=…` (the magnifier in the site's header), over live pages and posts in
//! the visitor's language. Pages stay searchable without it (the pages module's `Page` and
//! `PageTranslation` are `searchable`, so `SEARCH_ENGINE` keeps their index); this module is the
//! page visitors search from, and `search:setup` gets a dedicated engine such as Meilisearch ready
//! (`setup`). Off with `SEARCH_ENABLED=false`, removed with `npm run module:remove search`.

pub mod setup;
pub mod site;

use laravel::config::search::Search as SearchSettings;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::modules::{Check, Module};
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Search = Search;

pub struct Search;

#[derive(Debug, Clone, Section)]
pub struct SearchConfig {
    /// Whether visitors can search the site.
    #[env("SEARCH_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Search {
    fn name(&self) -> &'static str {
        "search"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<SearchConfig>().enabled
    }

    fn checks(&self, config: &Config) -> Vec<Check> {
        setup::checks(config.section::<SearchSettings>(), config.app.env.is_production())
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route
                .get("/search", site::index)
                .middleware(Throttle::per_minute(60).bucket("search"));
        }
    }

    /// Tells the site's header to show the search link.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        let on = laravel::config().section::<SearchConfig>().enabled;
        match (bundle, on) {
            (Bundle::Site, true) => Some(json!({ "enabled": true })),
            _ => None,
        }
    }
}
