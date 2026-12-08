//! Modules: optional features that live in `modules/<name>/` and switch on with one line in
//! `cms.modules.json` (`npm run module:add <name>`). See docs/modules.md.
//!
//! A module is compiled into the app: its Rust code (`src/lib.rs`) is a module of this crate, so it
//! uses the models, middleware and helpers directly. It hands the core a [`Module`], and the core
//! asks every installed module for its routes, broadcast channels, shared props and the origins its
//! pages need in the content security policy. Anything else (events, config sections, ts-rs types)
//! is discovered like the core's own. The frontend half (pages, admin navigation, translations) is
//! wired up by resources/js/vite/modules.ts from the same list.

use laravel::broadcast::Channels;
use laravel::config::Config;
use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::config::cms::AppRole;
use crate::support::i18n::Bundle;

// Written by build.rs: `pub mod <name>;` per installed module, `INSTALLED` and `PAGES`.
include!(concat!(env!("OUT_DIR"), "/modules.rs"));

/// What a module adds to the core. Every method has a default, so a module implements only what it uses.
pub trait Module: Sync {
    /// The module's folder name, also the key of its shared props.
    fn name(&self) -> &'static str;

    /// Whether the module is switched on in this configuration (an installed module can still be
    /// off, such as the examples without `EXAMPLES_ENABLED`). A module that's off adds no routes
    /// or channels.
    fn enabled(&self, _config: &Config) -> bool {
        true
    }

    /// Web routes, registered with the core's after the site and admin pages. `role` says which
    /// service is running: site routes only where it serves the site, admin routes only where it
    /// serves the admin.
    fn routes(&self, _route: &mut Router, _role: AppRole) {}

    /// Who may listen to the module's private and presence broadcast channels.
    fn channels(&self, _channels: &mut Channels) {}

    /// Shared props for every page of `bundle`, as `modules.<name>` (never top-level, so a module
    /// can't shadow a core prop). `None` leaves the key out.
    fn props(&self, _bundle: Bundle) -> Option<Value> {
        None
    }

    /// Origins the module's pages load from or send to, added to the content security policy of
    /// `bundle`. Only `https://` origins are accepted; anything else is ignored with a warning.
    fn csp(&self, _bundle: Bundle) -> Csp {
        Csp::default()
    }
}

/// Origins for the policy's `img-src`, `connect-src`, `font-src` and `frame-src`. Scripts need no
/// entry: they are trusted by nonce and `'strict-dynamic'` wherever they come from.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Csp {
    pub img: Vec<String>,
    pub connect: Vec<String>,
    pub font: Vec<String>,
    pub frame: Vec<String>,
}

impl Csp {
    fn extend(&mut self, other: Csp) {
        self.img.extend(other.img);
        self.connect.extend(other.connect);
        self.font.extend(other.font);
        self.frame.extend(other.frame);
    }

    fn keep_https_origins(&mut self, module: &str) {
        for list in [&mut self.img, &mut self.connect, &mut self.font, &mut self.frame] {
            list.retain(|origin| {
                let valid = is_https_origin(origin);
                if !valid {
                    tracing::warn!(module, origin, "a module asked the content security policy for something other than an https:// origin; ignored");
                }
                valid
            });
            list.sort();
            list.dedup();
        }
    }
}

/// Every installed module, in `cms.modules.json` order.
pub fn installed() -> &'static [&'static dyn Module] {
    INSTALLED
}

/// Whether the module called `name` is compiled in.
pub fn is_installed(name: &str) -> bool {
    INSTALLED.iter().any(|module| module.name() == name)
}

/// The installed modules that are switched on in `config`.
pub fn enabled(config: &Config) -> Vec<&'static dyn Module> {
    INSTALLED
        .iter()
        .copied()
        .filter(|module| module.enabled(config))
        .collect()
}

pub fn routes(route: &mut Router, role: AppRole, modules: &[&'static dyn Module]) {
    for module in modules {
        module.routes(route, role);
    }
}

pub fn channels(channels: &mut Channels, modules: &[&'static dyn Module]) {
    for module in modules {
        module.channels(channels);
    }
}

/// The `modules` shared prop: each module's props under its name.
pub fn props(bundle: Bundle) -> Map<String, Value> {
    INSTALLED
        .iter()
        .filter_map(|module| Some((module.name().to_owned(), module.props(bundle)?)))
        .collect()
}

/// Every module's origins for `bundle`, checked and de-duplicated.
pub fn csp(bundle: Bundle) -> Csp {
    let mut merged = Csp::default();
    for module in INSTALLED {
        let mut csp = module.csp(bundle);
        csp.keep_https_origins(module.name());
        merged.extend(csp);
    }
    merged.keep_https_origins("all");
    merged
}

/// The Vite entry of each module page, by bundle (`site`, `admin`) and component name, so the root
/// views can preload it like a core page.
pub fn pages() -> Value {
    let mut bundles = Map::new();
    for (bundle, component, entry) in PAGES {
        bundles
            .entry(*bundle)
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
            .expect("an object")
            .insert((*component).to_owned(), Value::String((*entry).to_owned()));
    }
    for bundle in ["site", "admin"] {
        bundles.entry(bundle).or_insert_with(|| Value::Object(Map::new()));
    }
    Value::Object(bundles)
}

fn is_https_origin(origin: &str) -> bool {
    let Some(host) = origin.strip_prefix("https://") else {
        return false;
    };
    !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '*'))
        && !host.starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_1_only_https_origins_reach_the_policy() {
        let mut csp = Csp {
            img: vec![
                "https://cdn.example.com".into(),
                "https://cdn.example.com".into(),
                "http://plain.example.com".into(),
                "https://evil.example.com; script-src *".into(),
                "'unsafe-inline'".into(),
                "*".into(),
            ],
            connect: vec!["https://api.example.com:8443".into(), "https://*.example.com".into()],
            ..Csp::default()
        };
        csp.keep_https_origins("test");

        assert_eq!(csp.img, ["https://cdn.example.com"]);
        assert_eq!(csp.connect, ["https://*.example.com", "https://api.example.com:8443"]);
    }
}
