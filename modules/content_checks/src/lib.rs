//! The editor's built-in content checks, run in the Checks panel and before publishing through
//! `PageHooks::content_checks`: missing alt text, skipped headings, empty or vague links, search
//! snippets that don't fit, walls of text and a missing share image. Off with
//! `CONTENT_CHECKS_ENABLED=false`, removed with `npm run module:remove content_checks`.

pub mod rules;

use laravel::config::{Config, Section};

use cms_kernel::modules::{Extensions, Module};
use cms_module_pages::hooks::{Content, PageHooks, Problem};

pub static MODULE: ContentChecks = ContentChecks;

pub struct ContentChecks;

#[derive(Debug, Clone, Section)]
pub struct ContentChecksConfig {
    /// Whether the built-in checks run in the editor's Checks panel and before publishing.
    #[env("CONTENT_CHECKS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for ContentChecks {
    fn name(&self) -> &'static str {
        "content_checks"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ContentChecksConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
    }
}

impl PageHooks for ContentChecks {
    fn content_checks(&self, content: &Content) -> Vec<Problem> {
        rules::rules(content)
    }
}
