//! Addresses: how the site's addresses name languages (`/en/…`, `/jp/…`), the rules for slugs made
//! from titles, and tidying mistyped addresses. The language rules come from `.env` (`ROUTES_*`),
//! because every address depends on them and every process (site, admin, queue worker) must build
//! the same ones; the slug and tidying rules are settings in the admin. Removed with
//! `npm run module:remove routes`. See docs/features/addresses.md.

pub mod language;
pub mod tidy;

use laravel::config::{Config, Section};
use laravel::http::MiddlewareGroup;

use cms_kernel::modules::settings::{self, Setting};
use cms_kernel::modules::{Check, Extensions, Module};
use cms_module_pages::hooks::{PageHooks, SlugRulesFuture};
use cms_module_pages::support::addresses::LanguageAddresses;
use cms_module_pages::support::slugs::{Fallback, SlugRules};

pub static MODULE: Routes = Routes;

pub struct Routes;

#[derive(Debug, Clone, Section)]
pub struct RoutesConfig {
    #[env("ROUTES_ENABLED", default = true)]
    pub enabled: bool,
    /// `others`: only languages other than the default have a prefix. `all`: every language does.
    #[env("ROUTES_LANGUAGE_PREFIX", default = "others")]
    pub language_prefix: String,
    /// `code:name` pairs, separated by commas: `ja:jp`.
    #[env("ROUTES_LANGUAGE_NAMES", default = "")]
    pub language_names: String,
    /// Whether a page whose address names a language shows the interface in it.
    #[env("ROUTES_ADDRESS_LANGUAGE", default = true)]
    pub address_language: bool,
}

/// Whether the module is on (its middleware runs for every installed module and checks this).
pub fn enabled() -> bool {
    laravel::config().section::<RoutesConfig>().enabled
}

const SETTINGS: &[Setting] = &[
    Setting::choice(
        "slug_fallback",
        "Slug for a title without Latin letters",
        &[
            ("random", "The type and random letters (page-k3x9q2ab)"),
            ("date", "Today's date (2026-12-14)"),
        ],
    )
    .help("Slugs use Latin letters and digits, so a Japanese title gets this instead. Staff can always type their own."),
    Setting::number("slug_max_length", "Longest slug", 20, 200, "80")
        .help("In characters. A longer slug ends at the last whole word that fits."),
    Setting::text("slug_skip_words", "Words to leave out of slugs")
        .help("Separated by commas, such as: a, an, the, of. A title made only of them keeps them."),
    Setting::toggle("tidy", "Tidy mistyped addresses")
        .default("1")
        .help("A content address that finds nothing is tried in lowercase, without doubled slashes or a trailing slash, and redirected there when a live item is at that address."),
];

impl Module for Routes {
    fn name(&self) -> &'static str {
        "routes"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<RoutesConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
    }

    fn booted<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(language::forget_old_addresses())
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn checks(&self, config: &Config) -> Vec<Check> {
        language::problems(config.section::<RoutesConfig>())
            .into_iter()
            .map(Check::error)
            .collect()
    }

    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new()
            .with(language::address_language)
            .with(tidy::tidy_addresses)
    }
}

impl PageHooks for Routes {
    fn language_addresses(&self) -> Option<LanguageAddresses> {
        Some(language::rules(laravel::config().section::<RoutesConfig>()))
    }

    fn slug_rules(&self) -> SlugRulesFuture<'_> {
        Box::pin(async {
            let settings = settings::of("routes".to_owned()).await?;
            let fallback = match settings.text("slug_fallback") {
                "date" => Fallback::Date,
                _ => Fallback::Random,
            };
            let skip_words = settings
                .text("slug_skip_words")
                .split(',')
                .map(|word| word.trim().to_lowercase())
                .filter(|word| !word.is_empty())
                .collect();

            Ok(Some(SlugRules {
                max_length: usize::try_from(settings.number("slug_max_length")).unwrap_or(80),
                fallback,
                skip_words,
            }))
        })
    }
}
