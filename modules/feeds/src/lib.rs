//! Atom feeds of live pages (docs/content.md#feeds): `/feed.xml` for the site and
//! `/tags/{slug}/feed.xml` for each tag, so readers can follow the site in a feed reader.
//! Off with `FEEDS_ENABLED=false`, removed with `npm run module:remove feeds`.

pub mod atom;
pub mod handlers;

use laravel::config::{Config, Section};
use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::config::cms::AppRole;
use cms_kernel::modules::Module;
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Feeds = Feeds;

pub struct Feeds;

#[derive(Debug, Clone, Section)]
pub struct FeedsConfig {
    /// Whether the site serves its Atom feeds and points pages at them.
    #[env("FEEDS_ENABLED", default = true)]
    pub enabled: bool,
}

fn enabled() -> bool {
    laravel::config().section::<FeedsConfig>().enabled
}

impl Module for Feeds {
    fn name(&self) -> &'static str {
        "feeds"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<FeedsConfig>().enabled
    }

    /// The feeds change only with the pages they list.
    fn cacheable_routes(&self) -> Vec<String> {
        vec!["/feed.xml".to_owned(), "/tags/{slug}/feed.xml".to_owned()]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/feed.xml", handlers::site);
            route.get("/tags/{slug}/feed.xml", handlers::tag);
        }
    }

    /// Every page offers the site's feed to browsers and feed readers.
    fn head(&self, bundle: Bundle) -> &'static str {
        match bundle {
            Bundle::Site => r#"<link rel="alternate" type="application/atom+xml" href="/feed.xml">"#,
            Bundle::Admin => "",
        }
    }

    /// Tells a tag's page to link its feed.
    fn props(&self, bundle: Bundle) -> Option<Value> {
        match bundle {
            Bundle::Site => Some(json!({ "enabled": enabled() })),
            Bundle::Admin => None,
        }
    }
}
