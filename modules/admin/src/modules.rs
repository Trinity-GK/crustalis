//! Admin → Modules: what's installed, read-only. Modules are added and removed with
//! `npm run module:add` / `module:remove`, then a rebuild, so the page only reports.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{self, ModuleCheck};

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "InstalledModule")]
pub struct Installed {
    name: &'static str,
    title: String,
    description: String,
    version: String,
    cms: String,
    enabled: bool,
    env: Vec<String>,
    checks: Vec<ModuleCheck>,
    permissions: Vec<ModulePermissionRow>,
    tables: Vec<String>,
    has_settings: bool,
}

#[derive(Serialize, TS)]
pub struct ModulePermissionRow {
    key: &'static str,
    label: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Manifest {
    description: String,
    version: String,
    cms: String,
    env: serde_json::Map<String, Value>,
    tables: Vec<String>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    laravel::abort_unless(user.can_do(Permission::SystemManage).await?, 403)?;

    let config = laravel::config();
    let checks = modules::checks(&config);
    let installed: Vec<Installed> = modules::installed()
        .iter()
        .map(|module| {
            let name = module.name();
            let manifest: Manifest = modules::manifests()
                .iter()
                .find(|(manifest, _)| *manifest == name)
                .and_then(|(_, json)| serde_json::from_str(json).ok())
                .unwrap_or_default();
            Installed {
                name,
                title: modules::title(name),
                description: manifest.description,
                version: manifest.version,
                cms: manifest.cms,
                enabled: module.enabled(&config),
                env: manifest.env.keys().cloned().collect(),
                checks: checks.iter().filter(|check| check.module == name).cloned().collect(),
                permissions: modules::permissions()
                    .iter()
                    .filter(|declared| declared.module == name)
                    .map(|declared| ModulePermissionRow {
                        key: declared.permission.key(),
                        label: cms_kernel::support::i18n::trans(declared.label),
                    })
                    .collect(),
                tables: manifest.tables,
                has_settings: !module.settings().is_empty(),
            }
        })
        .collect();

    Ok(inertia::render("admin/Modules", props! { installed }))
}
