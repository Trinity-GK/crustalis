//! Self-hosted web fonts: the families in `vite.config.ts` are downloaded at build time, staff choose
//! the body and heading fonts under Admin → Settings → Fonts, and every page links only those. Off
//! with `FONTS_ENABLED=false`, removed with `npm run module:remove fonts`: pages then use the
//! visitor's system fonts.

pub mod fonts;

use laravel::config::{Config, Section};
use laravel::http::MiddlewareGroup;

use cms_kernel::modules::{Module, Setting};
use cms_kernel::support::i18n;

pub static MODULE: Fonts = Fonts;

pub struct Fonts;

#[derive(Debug, Clone, Section)]
pub struct FontsEnabled {
    /// Whether pages use the fonts chosen in Settings rather than system fonts.
    #[env("FONTS_ENABLED", default = true)]
    pub enabled: bool,
}

const SETTINGS: &[Setting] = &[
    Setting::choice_from("body", "Body font", body_fonts, "inter")
        .help("The families in vite.config.ts, downloaded when the site is built (npm run build)."),
    Setting::choice_from("heading", "Heading font", heading_fonts, "lora"),
];

fn body_fonts() -> Vec<(String, String)> {
    with_families(i18n::trans("System font"))
}

fn heading_fonts() -> Vec<(String, String)> {
    with_families(i18n::trans("Same as body text"))
}

fn with_families(system: String) -> Vec<(String, String)> {
    std::iter::once((fonts::SYSTEM.to_owned(), system))
        .chain(fonts::available().into_iter().map(|font| (font.alias, font.family)))
        .collect()
}

impl Module for Fonts {
    fn name(&self) -> &'static str {
        "fonts"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<FontsEnabled>().enabled
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new().with(fonts::share_fonts)
    }
}
