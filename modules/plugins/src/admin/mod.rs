//! Admin → Plugins. The operations here are shared with the AI tools (`crate::tools`), so both
//! go through the same checks and leave the same audit entries.

pub mod plugin_mail_limits;
pub mod plugin_screens;
pub mod plugin_settings;
pub mod plugin_sites;
pub mod plugins;

use std::collections::BTreeMap;

use laravel::model::{create, update};
use laravel::validation::{InvalidInput, invalid};
use serde::Serialize;
use serde_json::{Map, Value, json};
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::{content_cache, sites};

use crate::models::{Plugin, PluginCode, PluginRecord, PluginSite};
use crate::package::Package;
use crate::registry::{self, Loaded};

/// A plugin as Admin → Plugins and the AI tools describe it: what it is, whether it's on for this
/// site, and everything it adds, for staff to review before switching it on.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PluginSummary {
    pub id: u64,
    pub key: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub homepage: Option<String>,
    /// The start of the signing key, or `None` for an unsigned package.
    pub signed_by: Option<String>,
    pub enabled: bool,
    pub permissions: Vec<Labelled>,
    pub settings: usize,
    pub blocks: Vec<BlockSummary>,
    pub links: Vec<Labelled>,
    pub origins: Vec<String>,
    pub languages: Vec<String>,
    /// What its code does and may use, when it has code.
    pub code: Option<CodeSummary>,
}

/// A plugin's code, for staff to review: what it may use and where it runs.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "PluginCode")]
pub struct CodeSummary {
    /// `records`, `content` and `http`.
    pub capabilities: Vec<String>,
    pub hosts: Vec<String>,
    /// Where its pages answer, such as `/plugins/reading-time/`, when it has any.
    pub routes: Option<String>,
    pub checks: bool,
    pub schedule: Vec<String>,
    pub tools: Vec<Labelled>,
    /// The events it hears.
    pub events: Vec<String>,
    /// Its admin screens: the address of each, and its label.
    pub screens: Vec<Labelled>,
    /// Whether it shows a card on the overview.
    pub dashboard: bool,
    /// Whether it shows a section under pages on the site.
    pub section: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "PluginLabelled")]
pub struct Labelled {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "PluginBlock")]
pub struct BlockSummary {
    pub kind: String,
    pub label: String,
    pub example: String,
}

pub fn summary(row: &Plugin, plugin: &Loaded) -> PluginSummary {
    let manifest = &plugin.manifest;
    let enabled = registry::here().iter().any(|active| active.plugin.id == row.id);
    let csp = &manifest.csp;
    let mut languages: Vec<String> = plugin.translations.keys().cloned().collect();
    languages.sort();

    PluginSummary {
        id: row.id,
        key: row.key.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        description: manifest.description.clone(),
        author: manifest.author.clone(),
        homepage: manifest.homepage.clone(),
        signed_by: row.signed_by.as_ref().map(|key| key.chars().take(12).collect()),
        enabled,
        permissions: manifest
            .permissions
            .iter()
            .map(|permission| Labelled {
                key: permission.key.clone(),
                label: registry::translate(plugin, &permission.label),
            })
            .collect(),
        settings: manifest.settings.len(),
        blocks: manifest
            .blocks
            .iter()
            .map(|block| BlockSummary {
                kind: block.kind.clone(),
                label: registry::translate(plugin, &block.label),
                example: block.example.clone(),
            })
            .collect(),
        links: manifest
            .nav
            .iter()
            .map(|link| Labelled {
                key: link.url.clone(),
                label: registry::translate(plugin, &link.label),
            })
            .collect(),
        origins: [&csp.img, &csp.frame, &csp.font, &csp.connect]
            .into_iter()
            .flatten()
            .cloned()
            .collect(),
        languages,
        code: manifest.code.as_ref().map(|code| CodeSummary {
            capabilities: code.capabilities.clone(),
            hosts: code.hosts.clone(),
            routes: code.routes.then(|| format!("/plugins/{}/", manifest.id)),
            checks: code.checks,
            schedule: code.schedule.clone(),
            tools: code
                .tools
                .iter()
                .map(|tool| Labelled {
                    key: tool.name.clone(),
                    label: registry::translate(plugin, &tool.description),
                })
                .collect(),
            events: code.events.clone(),
            screens: code
                .screens
                .iter()
                .map(|screen| Labelled {
                    key: format!("/admin/plugins/{}/screens{}", manifest.id, screen.path),
                    label: registry::translate(plugin, &screen.label),
                })
                .collect(),
            dashboard: code.dashboard.is_some(),
            section: code.section,
        }),
    }
}

/// Every installed plugin, as loaded, with its row.
pub async fn all() -> laravel::Result<Vec<(Plugin, std::sync::Arc<Loaded>)>> {
    registry::load().await?;
    let loaded = registry::installed();
    let rows = Plugin::query().order_by(Plugin::name).get().await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let plugin = loaded.iter().find(|plugin| plugin.id == row.id)?.clone();
            Some((row, plugin))
        })
        .collect())
}

/// The loaded form of `row`.
pub async fn loaded(row: &Plugin) -> laravel::Result<std::sync::Arc<Loaded>> {
    registry::load().await?;
    registry::installed()
        .into_iter()
        .find(|plugin| plugin.id == row.id)
        .ok_or_else(|| laravel::abort(404))
}

/// What happened to an uploaded package.
pub enum Installed {
    New(Plugin),
    Updated(Plugin),
    /// Updated, and it asks for more than before, so it's off everywhere until staff switch it on again.
    UpdatedAndOff(Plugin),
}

/// Installs a checked package, or updates the installed plugin with the same id.
pub async fn install(user: &User, package: Package) -> laravel::Result<Installed> {
    let manifest_json = serde_json::to_string(&package.manifest)?;
    let files_json = serde_json::to_string(&package.files)?;
    let manifest = &package.manifest;

    let Some(mut row) = Plugin::query().filter(Plugin::key.eq(&manifest.id)).first().await? else {
        let row = create!(Plugin {
            key: &manifest.id,
            name: &manifest.name,
            version: &manifest.version,
            manifest: &manifest_json,
            files: &files_json,
            digest: &package.digest,
            signed_by: package.signed_by.clone(),
        })
        .await?;
        store_code(row.id, &package).await?;
        Entry::new(
            "plugin.installed",
            format!("Installed the plugin {} {}", manifest.name, manifest.version),
        )
        .by(user.id)
        .on("plugin", row.id)
        .with(json!({ "signed_by": package.signed_by }))
        .record()
        .await;
        registry::load().await?;
        return Ok(Installed::New(row));
    };

    // An update can't take a plugin back to an older (perhaps vulnerable) version, or come from
    // someone other than whoever signed the installed one.
    let older = match (
        semver::Version::parse(&row.version),
        semver::Version::parse(&manifest.version),
    ) {
        (Ok(installed), Ok(offered)) => offered <= installed,
        _ => false,
    };
    if older {
        invalid!(file => format!("Version {} is installed: an update must be newer.", row.version));
    }
    if row.signed_by.is_some() && row.signed_by != package.signed_by {
        invalid!(file => "This plugin was signed by someone else. Remove the installed plugin first if you trust the new signer.");
    }

    let before: crate::package::Manifest = serde_json::from_str(&row.manifest)?;
    let asks_more = asks_more(&before, manifest);
    let on = sites_where_on(row.id).await?;
    update!(row {
        name: &manifest.name,
        version: &manifest.version,
        manifest: &manifest_json,
        files: &files_json,
        digest: &package.digest,
        signed_by: package.signed_by.clone(),
    })
    .await?;
    store_code(row.id, &package).await?;
    if asks_more {
        PluginSite::query()
            .filter(PluginSite::plugin_id.eq(row.id))
            .update()
            .enabled(false)
            .await?;
    }
    Entry::new(
        "plugin.updated",
        format!(
            "Updated the plugin {} from {} to {}",
            manifest.name, before.version, manifest.version
        ),
    )
    .by(user.id)
    .on("plugin", row.id)
    .with(json!({ "signed_by": package.signed_by, "switched_off": asks_more }))
    .record()
    .await;
    registry::load().await?;
    refresh_sites(&on).await?;

    Ok(if asks_more {
        Installed::UpdatedAndOff(row)
    } else {
        Installed::Updated(row)
    })
}

/// Keeps the package's code, replacing what an earlier version had, or drops it.
async fn store_code(plugin_id: u64, package: &Package) -> laravel::Result<()> {
    let stored = PluginCode::query()
        .filter(PluginCode::plugin_id.eq(plugin_id))
        .first()
        .await?;
    match (stored, &package.code) {
        (Some(mut stored), Some(code)) => {
            update!(stored {
                digest: &package.digest,
                code: code.as_slice(),
            })
            .await?;
        }
        (None, Some(code)) => {
            create!(PluginCode {
                plugin_id,
                digest: &package.digest,
                code: code.as_slice(),
            })
            .await?;
        }
        (Some(stored), None) => stored.delete().await?,
        (None, None) => {}
    }
    Ok(())
}

/// Whether `after` adds a permission, sidebar link, origin or anything its code may do that
/// `before` didn't have.
fn asks_more(before: &crate::package::Manifest, after: &crate::package::Manifest) -> bool {
    let new_permission = after
        .permissions
        .iter()
        .any(|permission| !before.permissions.iter().any(|old| old.key == permission.key));
    let new_link = after.nav.iter().any(|link| {
        !before
            .nav
            .iter()
            .any(|old| old.url == link.url && old.permission == link.permission)
    });
    // By directive: an origin allowed images before isn't allowed frames by that.
    let origins = |manifest: &crate::package::Manifest| -> Vec<String> {
        let csp = &manifest.csp;
        [
            ("img", &csp.img),
            ("frame", &csp.frame),
            ("font", &csp.font),
            ("connect", &csp.connect),
        ]
        .into_iter()
        .flat_map(|(directive, origins)| origins.iter().map(move |origin| format!("{directive} {origin}")))
        .collect()
    };
    let old_origins = origins(before);
    let old_code = before.code.clone().unwrap_or_default();
    let code_asks_more = after.code.as_ref().is_some_and(|code| {
        before.code.is_none()
            || code
                .capabilities
                .iter()
                .any(|capability| !old_code.capabilities.contains(capability))
            || code.hosts.iter().any(|host| !old_code.hosts.contains(host))
            || code.routes && !old_code.routes
            || code.checks && !old_code.checks
            || code.schedule.iter().any(|name| !old_code.schedule.contains(name))
            || code.tools.iter().any(|tool| {
                !old_code
                    .tools
                    .iter()
                    .any(|old| old.name == tool.name && old.permission == tool.permission)
            })
            || code.events.iter().any(|event| !old_code.events.contains(event))
            || code
                .mail
                .iter()
                .flat_map(|mail| &mail.to)
                .any(|kind| !old_code.mail.iter().flat_map(|mail| &mail.to).any(|old| old == kind))
            || code.screens.iter().any(|screen| {
                !old_code
                    .screens
                    .iter()
                    .any(|old| old.path == screen.path && old.permission == screen.permission)
            })
            || code
                .dashboard
                .as_ref()
                .is_some_and(|card| old_code.dashboard.as_ref() != Some(card))
            || (code.section && !old_code.section)
    });
    new_permission || new_link || code_asks_more || origins(after).iter().any(|origin| !old_origins.contains(origin))
}

/// Removes a plugin from every site, with its settings.
pub async fn remove(user: &User, row: Plugin) -> laravel::Result<()> {
    let on = sites_where_on(row.id).await?;
    let (id, name) = (row.id, row.name.clone());
    PluginSite::query()
        .filter(PluginSite::plugin_id.eq(id))
        .delete()
        .await?;
    PluginCode::query()
        .filter(PluginCode::plugin_id.eq(id))
        .delete()
        .await?;
    PluginRecord::query()
        .filter(PluginRecord::plugin_id.eq(id))
        .delete()
        .await?;
    crate::models::PersonToken::query()
        .filter(crate::models::PersonToken::plugin_id.eq(id))
        .delete()
        .await?;
    crate::models::PluginMail::query()
        .filter(crate::models::PluginMail::plugin_id.eq(id))
        .delete()
        .await?;
    crate::deferred::drop_for(id, None).await?;
    row.delete().await?;

    Entry::new("plugin.removed", format!("Removed the plugin {name}"))
        .by(user.id)
        .on("plugin", id)
        .record()
        .await;
    registry::load().await?;
    refresh_sites(&on).await
}

/// Switches a plugin on or off for the current site.
pub async fn switch(user: &User, row: &Plugin, on: bool) -> laravel::Result<()> {
    let site = sites::current_id();
    match here(row.id).await? {
        Some(mut existing) => update!(existing { enabled: on }).await?,
        None => {
            create!(PluginSite {
                plugin_id: row.id,
                site_id: site,
                enabled: on,
                settings: None::<String>,
            })
            .await?;
        }
    }

    if !on {
        crate::deferred::drop_for(row.id, Some(site)).await?;
    }
    let (event, verb) = match on {
        true => ("plugin.enabled", "Switched on"),
        false => ("plugin.disabled", "Switched off"),
    };
    Entry::new(event, format!("{verb} the plugin {}", row.name))
        .by(user.id)
        .on("plugin", row.id)
        .record()
        .await;
    registry::load().await?;
    content_cache::changed().await
}

/// The plugin's settings on the current site, as stored values by key.
pub async fn values(row: &Plugin, plugin: &Loaded) -> laravel::Result<BTreeMap<&'static str, String>> {
    let stored = here(row.id).await?.and_then(|site| site.settings);
    Ok(plugin.values(stored.as_deref()))
}

/// Saves the plugin's settings on the current site, once every value checks out.
pub async fn configure(user: &User, row: &Plugin, plugin: &Loaded, sent: &Map<String, Value>) -> laravel::Result<()> {
    let mut accepted: BTreeMap<&str, String> = BTreeMap::new();
    let mut errors = InvalidInput::new();
    for setting in plugin.settings {
        let value = sent.get(setting.key).cloned().unwrap_or(match setting.kind {
            cms_kernel::modules::settings::Kind::Toggle => Value::Bool(false),
            _ => Value::Null,
        });
        match setting.accept(&value) {
            Ok(value) => {
                accepted.insert(setting.key, value);
            }
            Err(message) => {
                errors.add(format!("values.{}", setting.key), message);
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let settings = serde_json::to_string(&accepted)?;
    match here(row.id).await? {
        Some(mut existing) => {
            update!(existing {
                settings: Some(settings)
            })
            .await?
        }
        None => {
            create!(PluginSite {
                plugin_id: row.id,
                site_id: sites::current_id(),
                enabled: false,
                settings: Some(settings),
            })
            .await?;
        }
    }

    Entry::new(
        "plugin.configured",
        format!("Changed the settings of the plugin {}", row.name),
    )
    .by(user.id)
    .on("plugin", row.id)
    .record()
    .await;
    registry::load().await?;
    content_cache::changed().await
}

async fn here(plugin_id: u64) -> laravel::Result<Option<PluginSite>> {
    PluginSite::query()
        .filter(PluginSite::plugin_id.eq(plugin_id))
        .filter(PluginSite::site_id.eq(sites::current_id()))
        .first()
        .await
}

async fn sites_where_on(plugin_id: u64) -> laravel::Result<Vec<u64>> {
    PluginSite::query()
        .filter(PluginSite::plugin_id.eq(plugin_id))
        .filter(PluginSite::enabled.eq(true))
        .pluck(PluginSite::site_id)
        .await
}

/// Pages cached on these sites may show the plugin's blocks: they're built again.
async fn refresh_sites(ids: &[u64]) -> laravel::Result<()> {
    let current = sites::current_id();
    for site in ids {
        sites::enter(*site);
        content_cache::changed().await?;
    }
    sites::enter(current);
    Ok(())
}
