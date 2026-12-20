//! Places on a map, like Leaflet or MapLibre with the Google Maps loader: a location field for
//! content types (`FieldKind::Location`), picked on a map in the editor or found by typing an
//! address; a `map` block for one place or every item of a type, always with a text list beside
//! it; and tiles from OpenFreeMap (no key, no cookies), a `.pmtiles` file on the site, or another
//! style staff choose. Addresses are looked up on the server only. Off with `MAPS_ENABLED=false`,
//! removed with `npm run module:remove maps`.

pub mod blocks;
mod demo;
pub mod geocoder;
pub mod places;
pub mod tiles;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::Permission;
use cms_kernel::modules::{Csp, Extensions, Module, SectionFuture, SeedHooks, Setting, Task};
use cms_kernel::support::i18n::Bundle;
use cms_module_pages::hooks::{Block, BlockType, PageHooks};

pub static MODULE: Maps = Maps;

pub struct Maps;

const TILES: &[(&str, &str)] = &[
    ("openfreemap", "OpenFreeMap (no key, no cookies)"),
    ("self_hosted", "A map file on this site (.pmtiles)"),
    ("custom", "Another map style"),
];

const GEOCODERS: &[(&str, &str)] = &[
    ("nominatim", "Nominatim (OpenStreetMap)"),
    ("photon", "Photon"),
    ("google", "Google"),
    ("off", "Off"),
];

/// Staff change these under Admin → Settings → Maps.
pub const SETTINGS: &[Setting] = &[
    Setting::choice("tiles", "Map tiles", TILES),
    Setting::text("file", "Map file (.pmtiles)")
        .help("Its address on this site, such as /storage/maps/city.pmtiles, or an https:// address."),
    Setting::text("glyphs", "Fonts for place names")
        .help("For a map file: an address ending in {fontstack}/{range}.pbf. Without one, the map has no labels."),
    Setting::text("style", "Map style address")
        .help("For another map style: a MapLibre style.json. {key} is replaced with the key below."),
    Setting::text("key", "Map key").help("Sent to visitors' browsers, so restrict it to this site with its provider."),
    Setting::text("hosts", "Other hosts the style loads from").help("https:// addresses, separated by commas."),
    Setting::toggle("ask_first", "Load the map only when the visitor asks")
        .help("Turn on when the map's host sets cookies or tracks visitors."),
    Setting::text("attribution", "Map credit").default("© OpenStreetMap contributors"),
    Setting::choice("geocoder", "Address search", GEOCODERS).destination(),
    Setting::text("photon", "Photon address").default(geocoder::PHOTON),
    Setting::secret("google_key", "Google geocoding key"),
];

#[derive(Debug, Clone, Section)]
pub struct MapsConfig {
    /// Whether maps, the map block and address search are served.
    #[env("MAPS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Maps {
    fn name(&self) -> &'static str {
        "maps"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<MapsConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn SeedHooks>(self);
        extensions.add::<dyn PageHooks>(self);
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/maps/places.json", places::index);
        }
        if role.serves_admin() {
            route.get("/admin/maps/places", places::search).middleware((
                Authenticate,
                require_permission(Permission::AdminAccess),
                require_verified_email,
                require_staff_two_factor,
                Throttle::per_minute(30).bucket("maps-search"),
            ));
        }
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    /// Where tiles come from, for the map script on both bundles (`modules.maps`).
    fn shared_props<'a>(&'a self, _bundle: Bundle, _locale: &'a str) -> SectionFuture<'a> {
        Box::pin(async move {
            let settings = cms_kernel::modules::settings::of("maps".to_owned()).await?;
            Ok(Some(serde_json::to_value(tiles::Tiles::of(&settings))?))
        })
    }

    /// The tile host, only when it's outside the site: a map file here needs nothing.
    fn csp_now<'a>(&'a self, _bundle: Bundle) -> std::pin::Pin<Box<dyn Future<Output = Csp> + Send + 'a>> {
        Box::pin(async move {
            let Ok(settings) = cms_kernel::modules::settings::of("maps".to_owned()).await else {
                return Csp::default();
            };
            let origins = tiles::Tiles::of(&settings).origins(settings.text("hosts"));
            Csp {
                img: origins.clone(),
                connect: origins,
                ..Csp::default()
            }
        })
    }
}

impl SeedHooks for Maps {
    fn demo(&self) -> Task<'_> {
        Box::pin(demo::demo())
    }
}

impl PageHooks for Maps {
    fn blocks(&self) -> &'static [Block] {
        blocks::BLOCKS
    }

    fn block_types(&self) -> Vec<BlockType> {
        blocks::block_types()
    }
}
