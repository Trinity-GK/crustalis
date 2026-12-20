//! Plugins admins install from Admin → Plugins without rebuilding the CMS: signed packages that
//! add permissions, settings, page blocks, sidebar links, translations and allowed origins as
//! data, and optionally code as a sandboxed WebAssembly component (`runtime`) for blocks, content
//! checks, pages under `/plugins/{id}/`, AI tools and scheduled runs (docs/plugins.md,
//! docs/features/plugins.md). Staff with `plugins.install` upload and
//! remove them for every site; staff with `plugins.manage` switch them on for a site and fill in
//! their settings. Off with `PLUGINS_ENABLED=false`, removed with `npm run module:remove plugins`.

pub mod admin;
pub mod console;
pub mod deferred;
pub mod events;
pub mod mail;
pub mod models;
pub mod package;
pub mod people;
pub mod registry;
pub mod runtime;
pub mod screen;
pub mod site;
pub mod template;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::{Value, json};

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{
    require_permission, require_permission_everywhere, require_staff_two_factor, require_verified_email,
};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{AccountHooks, Card, Csp, DashboardHooks, Extensions, Module, SectionFuture};
use cms_kernel::support::i18n::Bundle;
use cms_module_pages::hooks::{BlockType, PageHooks};
use cms_module_pages::support::blocks::Fields;
use cms_module_pages::support::content_checks::{Content, Problem};

/// Requests each visitor may make to plugins' pages (`/plugins/<id>/…`) a minute, all plugins together.
pub const PAGE_REQUESTS_PER_MINUTE: u32 = 60;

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

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn DashboardHooks>(self);
        extensions.add::<dyn PageHooks>(self);
    }

    fn configure(&self, config: &mut Config) {
        config.set(registry::Registry::default());
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            // Each request runs the plugin's code, so a visitor can't make it run without end.
            route
                .prefix("/plugins/{plugin}")
                .middleware(Throttle::per_minute(PAGE_REQUESTS_PER_MINUTE).bucket("plugin-pages"))
                .group(|route| {
                    route.get("/", site::index);
                    route.get("/{*path}", site::show);
                    route.post("/{*path}", site::store);
                });
        }
        if role.serves_admin() {
            // A plugin's own screens: each checks its own permission (admin::plugin_screens).
            route
                .prefix("/admin/plugins/{plugin}/screens")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::plugin_screens::index);
                    route.get("/{*path}", admin::plugin_screens::show);
                    route.post("/{*path}", admin::plugin_screens::store);
                });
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
                        .middleware(require_permission_everywhere(INSTALL));
                    route.get("/{plugin}", admin::plugins::show);
                    route
                        .delete("/{plugin}", admin::plugins::destroy)
                        .middleware(require_permission_everywhere(INSTALL));
                    route.put("/{plugin}/site", admin::plugin_sites::update);
                    route.put("/{plugin}/mail-limits", admin::plugin_mail_limits::update);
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
            let mut links: Vec<Value> = Vec::new();
            for active in registry::here() {
                let manifest = &active.plugin.manifest;
                for link in &manifest.nav {
                    links.push(json!({
                        "label": registry::translate(&active.plugin, &link.label),
                        "to": link.url,
                        "icon": link.icon.as_deref().unwrap_or("i-lucide-puzzle"),
                        "permission": link.permission,
                        "under": link.under,
                    }));
                }
                let screens = manifest
                    .code
                    .as_ref()
                    .map(|code| code.screens.as_slice())
                    .unwrap_or_default();
                for screen in screens.iter().filter(|_| active.plugin.code.is_some()) {
                    links.push(json!({
                        "label": registry::translate(&active.plugin, &screen.label),
                        "to": format!("/admin/plugins/{}/screens{}", manifest.id, screen.path),
                        "icon": screen.icon.as_deref().unwrap_or("i-lucide-puzzle"),
                        "permission": screen.permission,
                        "under": screen.under,
                    }));
                }
            }
            Ok(Some(json!({ "links": links })))
        })
    }
}

impl AccountHooks for Plugins {
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let records = models::PluginRecord::query()
                .filter(models::PluginRecord::user_id.eq(user.id))
                .order_by(models::PluginRecord::id)
                .get()
                .await?;
            let waiting = deferred::about(user).await?;
            if records.is_empty() && waiting.is_empty() {
                return Ok(None);
            }
            let plugins = models::Plugin::query().get().await?;
            let name = |id| {
                plugins
                    .iter()
                    .find(|plugin| plugin.id == id)
                    .map_or("", |plugin| &plugin.key)
            };
            Ok(Some(json!(
                records
                    .iter()
                    .map(|record| json!({
                        "plugin": name(record.plugin_id),
                        "site_id": record.site_id,
                        "collection": record.collection,
                        "key": record.key,
                        "value": record.value,
                        "updated_at": record.updated_at,
                    }))
                    // Calls put off with data that names them, as they'll run.
                    .chain(waiting.iter().map(|call| json!({
                        "plugin": name(call.plugin_id),
                        "site_id": call.site_id,
                        "later": call.name,
                        "data": call.data,
                        "due_at": call.due_at,
                    })))
                    .collect::<Vec<_>>()
            )))
        })
    }

    fn forget<'a>(&'a self, user: &'a User) -> cms_kernel::modules::Task<'a> {
        Box::pin(async move {
            models::PluginRecord::query()
                .filter(models::PluginRecord::user_id.eq(user.id))
                .delete()
                .await?;
            for call in deferred::about(user).await? {
                call.delete().await?;
            }
            people::forget(user).await
        })
    }
}

impl DashboardHooks for Plugins {
    /// The overview cards of the plugins on for this site that show one to this person.
    fn dashboard(&self, user: &User) -> Option<Card> {
        let user = user.clone();
        Some(Box::pin(async move {
            let mut cards = Vec::new();
            for active in registry::here() {
                let (Some(code), Some(declared)) = (
                    &active.plugin.code,
                    active
                        .plugin
                        .manifest
                        .code
                        .as_ref()
                        .and_then(|code| code.dashboard.as_ref()),
                ) else {
                    continue;
                };
                if !holds(&user, declared.permission.as_deref()).await? {
                    continue;
                }
                let Some(json) = code.dashboard_card(&active.caller, runtime::user(&user)).await else {
                    continue;
                };
                match screen::read(&json, false) {
                    Ok(card) => {
                        let manifest = &active.plugin.manifest;
                        let first = manifest.code.as_ref().and_then(|code| code.screens.first());
                        let link = match first {
                            Some(first) if holds(&user, first.permission.as_deref()).await? => {
                                Some(format!("/admin/plugins/{}/screens{}", manifest.id, first.path))
                            }
                            _ => None,
                        };
                        cards.push(json!({ "key": manifest.id, "link": link, "card": card }));
                    }
                    Err(error) => {
                        tracing::warn!(plugin = active.plugin.manifest.id, %error, "plugin sent a card the admin can't draw")
                    }
                }
            }
            Ok((!cards.is_empty()).then(|| json!({ "cards": cards })))
        }))
    }
}

impl PageHooks for Plugins {
    /// The page fields of the plugins on for this site, each under the plugin's id.
    fn page_fields_now(&self) -> Vec<cms_module_pages::hooks::fields::Group> {
        registry::here()
            .iter()
            .map(|active| cms_module_pages::hooks::fields::Group {
                name: registry::intern(&active.plugin.manifest.id),
                title: registry::translate(&active.plugin, &active.plugin.manifest.name),
                fields: active.plugin.page_fields,
            })
            .collect()
    }

    /// The sections of the plugins on for this site that show one under `page`, sanitized.
    fn page_section<'a>(&'a self, page: &'a cms_module_pages::models::Page) -> SectionFuture<'a> {
        Box::pin(async move {
            let mut sections = Vec::new();
            for active in registry::here() {
                let shows = active.plugin.manifest.code.as_ref().is_some_and(|code| code.section);
                let Some(code) = active.plugin.code.as_ref().filter(|_| shows) else {
                    continue;
                };
                let Some(html) = code.page_section(&active.caller, page.clone()).await else {
                    continue;
                };
                let html = cms_module_pages::support::markdown::clean(&html);
                if !html.trim().is_empty() {
                    sections.push(json!({ "key": active.plugin.manifest.id, "html": html }));
                }
            }
            Ok((!sections.is_empty()).then(|| json!({ "sections": sections })))
        })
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

    fn block_types_now(&self) -> Vec<BlockType> {
        registry::here()
            .iter()
            .flat_map(|active| active.plugin.manifest.blocks.iter())
            .map(|block| BlockType::from_example(&block.kind, &block.label, &block.example).icon("i-lucide-puzzle"))
            .collect()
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
}

/// Whether `user` holds the permission a plugin names, if it names one.
async fn holds(user: &User, key: Option<&str>) -> laravel::Result<bool> {
    match key {
        None => Ok(true),
        Some(key) => match Permission::from_key(key) {
            Some(permission) => user.can_do(permission).await,
            None => Ok(false),
        },
    }
}

/// Runs the plugins that asked for `hourly` or `daily` (`plugins:schedule`), and every minute the
/// calls they put off (`plugins:deferred`).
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
    schedule
        .command("plugins:deferred")
        .cron("* * * * *")
        .on_one_runner()
        .without_overlapping();
}
