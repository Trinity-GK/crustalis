//! Plugins admins install from Admin → Plugins without rebuilding the CMS: signed packages that
//! add permissions, settings, page blocks, sidebar links, translations and allowed origins as
//! data, and optionally code as a sandboxed WebAssembly component (`runtime`) for blocks, content
//! checks, pages under `/plugins/{id}/`, AI tools and scheduled runs (docs/plugins.md,
//! docs/features/plugins.md). Staff with `plugins.install` upload and
//! remove them for every site; staff with `plugins.manage` switch them on for a site and fill in
//! their settings. Off with `PLUGINS_ENABLED=false`, removed with `npm run module:remove plugins`.

pub mod admin;
pub mod console;
pub mod models;
pub mod package;
pub mod registry;
pub mod runtime;
pub mod site;
pub mod template;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::{Value, json};

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::modules::{Csp, Module, SectionFuture};
use cms_kernel::support::blocks::Fields;
use cms_kernel::support::content_checks::{Content, Problem};
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Plugins = Plugins;

pub struct Plugins;

/// Switch plugins on and off for the current site, and change their settings there.
pub const MANAGE: Permission = Permission::Module("plugins.manage");
/// Upload and remove plugin packages, for every site.
pub const INSTALL: Permission = Permission::Module("plugins.install");

#[derive(Debug, Clone, Section)]
pub struct PluginsConfig {
    /// Whether Admin → Plugins is served and the switched-on plugins are used.
    #[env("PLUGINS_ENABLED", default = true)]
    pub enabled: bool,
    /// Base64 ed25519 public keys, comma-separated, whose signatures make a package installable.
    #[env("PLUGINS_TRUSTED_KEYS", default = "")]
    pub trusted_keys: String,
    /// Accept unsigned packages, for writing plugins locally.
    #[env("PLUGINS_ALLOW_UNSIGNED", default = false)]
    pub allow_unsigned: bool,
}

impl PluginsConfig {
    pub fn trusted(&self) -> Vec<String> {
        self.trusted_keys
            .split(',')
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

/// The values a block's template reads: the fence's lines and the plugin's settings.
struct BlockValues<'a> {
    fields: Fields<'a>,
    active: &'a registry::Active,
}

impl template::Values for BlockValues<'_> {
    fn get(&self, name: &str) -> Option<String> {
        match name.strip_prefix("settings.") {
            Some(key) => self.active.values.get(key).cloned(),
            None => self.fields.get(name).map(str::to_owned),
        }
    }
}

impl Module for Plugins {
    fn name(&self) -> &'static str {
        "plugins"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<PluginsConfig>().enabled
    }

    fn configure(&self, config: &mut Config) {
        config.set(registry::Registry::default());
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/plugins/{plugin}", site::index);
            route.get("/plugins/{plugin}/{*path}", site::show);
            route.post("/plugins/{plugin}/{*path}", site::store);
        }
        if role.serves_admin() {
            route
                .prefix("/admin/plugins")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::plugins::index);
                    route
                        .post("/", admin::plugins::store)
                        .middleware(require_permission(INSTALL));
                    route.get("/{plugin}", admin::plugins::show);
                    route
                        .delete("/{plugin}", admin::plugins::destroy)
                        .middleware(require_permission(INSTALL));
                    route.put("/{plugin}/site", admin::plugin_sites::update);
                    route.get("/{plugin}/settings", admin::plugin_settings::edit);
                    route
                        .put("/{plugin}/settings", admin::plugin_settings::update)
                        .middleware(precognitive);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[
            (MANAGE, "Switch plugins on and off and change their settings"),
            (INSTALL, "Install and remove plugins on every site"),
        ]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    /// Loads the plugins, then keeps them current: a change made by another process (the admin,
    /// when the site runs separately) shows up within `registry::POLL_SECONDS`.
    fn booted<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async {
            if let Err(error) = registry::load().await {
                tracing::debug!(%error, "no plugins loaded");
            }
            if laravel::config().app.env != laravel::config::app::Environment::Testing {
                registry::keep_loaded();
            }
        })
    }

    fn permissions_now(&self) -> Vec<(Permission, &'static str)> {
        registry::here()
            .iter()
            .flat_map(|active| active.plugin.permissions.iter().copied())
            .collect()
    }

    fn block_now(&self, kind: &str, source: &str) -> Option<String> {
        registry::here().iter().find_map(|active| {
            if let Some(template) = active.plugin.blocks.get(kind) {
                return Some(template::render(
                    template,
                    &BlockValues {
                        fields: Fields::parse(source),
                        active,
                    },
                ));
            }
            let declared = active.plugin.manifest.blocks.iter().any(|block| block.kind == kind);
            let code = active.plugin.code.as_ref().filter(|_| declared)?;
            Some(code.render_block(&active.caller, kind, source).unwrap_or_default())
        })
    }

    fn is_block_now(&self, kind: &str) -> bool {
        registry::here()
            .iter()
            .any(|active| active.plugin.manifest.blocks.iter().any(|block| block.kind == kind))
    }

    fn content_checks(&self, content: &Content) -> Vec<Problem> {
        registry::here()
            .iter()
            .filter(|active| active.plugin.manifest.code.as_ref().is_some_and(|code| code.checks))
            .filter_map(|active| Some(active.plugin.code.as_ref()?.content_checks(&active.caller, content)))
            .flatten()
            .collect()
    }

    fn translations_now(&self, locale: &str, _bundle: Bundle) -> Vec<(String, String)> {
        registry::here()
            .iter()
            .filter_map(|active| active.plugin.translations.get(locale))
            .flat_map(|strings| strings.iter().map(|(source, target)| (source.clone(), target.clone())))
            .collect()
    }

    fn translate_now(&self, locale: &str, text: &str) -> Option<String> {
        registry::here()
            .iter()
            .find_map(|active| active.plugin.translate(locale, text).map(str::to_owned))
    }

    fn csp_now<'a>(&'a self, bundle: Bundle) -> std::pin::Pin<Box<dyn Future<Output = Csp> + Send + 'a>> {
        Box::pin(async move {
            let mut csp = Csp::default();
            if bundle == Bundle::Site {
                for active in registry::here() {
                    let declared = &active.plugin.manifest.csp;
                    csp.extend(Csp {
                        img: declared.img.clone(),
                        frame: declared.frame.clone(),
                        font: declared.font.clone(),
                        connect: declared.connect.clone(),
                    });
                }
            }
            csp
        })
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show Admin → Plugins.
    fn props(&self, bundle: Bundle) -> Option<Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<PluginsConfig>().enabled })),
            Bundle::Site => None,
        }
    }

    /// The sidebar links of the plugins switched on for this site, in the viewer's language.
    fn shared_props<'a>(&'a self, bundle: Bundle, _locale: &'a str) -> SectionFuture<'a> {
        Box::pin(async move {
            if bundle != Bundle::Admin {
                return Ok(None);
            }
            let links: Vec<Value> = registry::here()
                .iter()
                .flat_map(|active| {
                    active.plugin.manifest.nav.iter().map(|link| {
                        json!({
                            "label": registry::translate(&active.plugin, &link.label),
                            "to": link.url,
                            "icon": link.icon.as_deref().unwrap_or("i-lucide-puzzle"),
                            "permission": link.permission,
                            "under": link.under,
                        })
                    })
                })
                .collect();
            Ok(Some(json!({ "links": links })))
        })
    }
}

/// Runs the plugins that asked for `hourly` or `daily` (`plugins:schedule`).
#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    if !config.section::<PluginsConfig>().enabled {
        return;
    }
    for (name, expression) in [("hourly", "0 * * * *"), ("daily", "30 3 * * *")] {
        schedule
            .command(format!("plugins:schedule {name}"))
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
