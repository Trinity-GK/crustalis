//! The installed plugins as this application last loaded them, and what the ones switched on for
//! the current site add. Each application keeps its own copy (`Module::configure`); it's loaded at
//! boot and reloaded every [`POLL_SECONDS`], so a plugin switched on in the admin reaches every
//! site process within seconds.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex, RwLock};
use std::time::Duration;

use serde_json::Value;

use cms_kernel::models::Permission;
use cms_kernel::modules::Setting;
use cms_kernel::modules::settings::Kind;
use cms_kernel::support::{i18n, sites};

use crate::models::{Plugin, PluginCode, PluginSite};
use crate::package::{ChoiceDef, Manifest, SettingDef};
use crate::runtime::{Caller, Code};

/// How often a process looks for plugins switched on, off or changed elsewhere.
pub const POLL_SECONDS: u64 = 5;

/// One installed plugin, built once per package.
#[derive(Debug)]
pub struct Loaded {
    pub id: u64,
    pub manifest: Manifest,
    pub settings: &'static [Setting],
    pub page_fields: &'static [Setting],
    pub permissions: Vec<(Permission, &'static str)>,
    /// Block templates by kind.
    pub blocks: HashMap<String, String>,
    /// Translations by locale, then by English text.
    pub translations: HashMap<String, HashMap<String, String>>,
    /// Its `plugin.wasm`, compiled.
    pub code: Option<Code>,
}

impl Loaded {
    /// The settings as saved on a site, with defaults for the rest.
    pub fn values(&self, stored: Option<&str>) -> BTreeMap<&'static str, String> {
        let stored: BTreeMap<String, String> = stored
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default();
        self.settings
            .iter()
            .map(|setting| {
                let value = stored
                    .get(setting.key)
                    .filter(|value| setting.accept(&as_json(setting, value)).is_ok())
                    .cloned()
                    .unwrap_or_else(|| setting.default.to_owned());
                (setting.key, value)
            })
            .collect()
    }

    pub fn translate(&self, locale: &str, text: &str) -> Option<&str> {
        self.translations.get(locale)?.get(text).map(String::as_str)
    }

    /// Who its code runs as on a site with these settings.
    fn caller(&self, values: &BTreeMap<&'static str, String>) -> Arc<Caller> {
        let code = self.manifest.code.clone().unwrap_or_default();
        Arc::new(Caller {
            plugin_id: self.id,
            key: self.manifest.id.clone(),
            capabilities: code.capabilities,
            hosts: code.hosts,
            recipients: code.mail.map(|mail| mail.to).unwrap_or_default(),
            settings: self
                .settings
                .iter()
                .map(|setting| {
                    let stored = values.get(setting.key).map_or(setting.default, String::as_str);
                    (setting.key.to_owned(), as_json(setting, stored))
                })
                .collect(),
        })
    }
}

/// A stored setting value as the JSON its form sends.
pub fn as_json(setting: &Setting, stored: &str) -> Value {
    match setting.kind {
        Kind::Toggle => Value::Bool(stored == "1"),
        Kind::Number { .. } => stored.parse::<i64>().map(Value::from).unwrap_or(Value::Null),
        _ => Value::String(stored.to_owned()),
    }
}

/// A plugin switched on for a site, with its settings there.
#[derive(Debug, Clone)]
pub struct Active {
    pub plugin: Arc<Loaded>,
    pub values: Arc<BTreeMap<&'static str, String>>,
    /// Who its code runs as here.
    pub caller: Arc<Caller>,
}

/// The plugins switched on for a site, from any site (the scheduler runs them for each).
pub fn on(site: u64) -> Vec<Active> {
    state().active.get(&site).cloned().unwrap_or_default()
}

/// Every site where a plugin is on.
pub fn sites() -> Vec<u64> {
    state().active.keys().copied().collect()
}

#[derive(Default)]
struct State {
    plugins: Vec<Arc<Loaded>>,
    /// The switched-on plugins of each site.
    active: HashMap<u64, Vec<Active>>,
}

/// This application's copy.
#[derive(Default)]
pub struct Registry {
    state: RwLock<Arc<State>>,
}

fn with_registry<T>(read: impl FnOnce(&Registry) -> T) -> Option<T> {
    laravel::context::Context::current()?;
    let config = laravel::config();
    config.get::<Registry>().map(read)
}

fn state() -> Arc<State> {
    with_registry(|registry| registry.state.read().map(|state| state.clone()).unwrap_or_default()).unwrap_or_default()
}

/// Every installed plugin.
pub fn installed() -> Vec<Arc<Loaded>> {
    state().plugins.clone()
}

/// The plugins switched on for the current site, in the order they were installed.
pub fn here() -> Vec<Active> {
    state().active.get(&sites::current_id()).cloned().unwrap_or_default()
}

/// Loads every plugin and where it's on, replacing what this application held.
pub async fn load() -> laravel::Result<()> {
    let rows = Plugin::query().order_by(Plugin::id).get().await?;
    let on = PluginSite::query()
        .filter(PluginSite::enabled.eq(true))
        .order_by(PluginSite::id)
        .get()
        .await?;

    let mut state = State::default();
    for row in &rows {
        let plugin = match built(row) {
            Some(plugin) => Some(plugin),
            None => {
                let code = match PluginCode::query()
                    .filter(PluginCode::plugin_id.eq(row.id) & PluginCode::digest.eq(&row.digest))
                    .first()
                    .await?
                {
                    // Compiling takes a while; off the request threads.
                    Some(stored) => tokio::task::spawn_blocking(move || crate::runtime::compile(&stored.code))
                        .await
                        .ok()
                        .and_then(Result::ok),
                    None => None,
                };
                build(row, code)
            }
        };
        match plugin {
            Some(plugin) => state.plugins.push(plugin),
            None => tracing::warn!(plugin = row.key, "an installed plugin couldn't be read; skipped"),
        }
    }
    // Builds of removed plugins and old versions go: a compiled module is large, and updating
    // often would otherwise keep every version in memory. (Their leaked strings are small.)
    BUILT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .retain(|(id, digest), _| rows.iter().any(|row| row.id == *id && row.digest == *digest));
    for site in on {
        if let Some(plugin) = state.plugins.iter().find(|plugin| plugin.id == site.plugin_id) {
            let values = Arc::new(plugin.values(site.settings.as_deref()));
            state.active.entry(site.site_id).or_default().push(Active {
                plugin: plugin.clone(),
                caller: plugin.caller(&values),
                values,
            });
        }
    }
    for active in state.active.values_mut() {
        active.sort_by_key(|active| active.plugin.id);
    }

    with_registry(|registry| {
        if let Ok(mut held) = registry.state.write() {
            *held = Arc::new(state);
        }
    });
    Ok(())
}

/// Reloads every [`POLL_SECONDS`], for as long as the application runs.
pub fn keep_loaded() {
    laravel::task::spawn(async {
        loop {
            tokio::time::sleep(Duration::from_secs(POLL_SECONDS)).await;
            if let Err(error) = load().await {
                tracing::warn!(%error, "plugins couldn't be reloaded");
            }
        }
    });
}

type Built = HashMap<(u64, String), Arc<Loaded>>;
static BUILT: LazyLock<Mutex<Built>> = LazyLock::new(Default::default);

/// A package built before, by its digest.
fn built(row: &Plugin) -> Option<Arc<Loaded>> {
    let built = BUILT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    built.get(&(row.id, row.digest.clone())).cloned()
}

/// Built once per package (by digest): the strings are leaked so settings and permissions are
/// `'static` like a module's, and an unchanged package is never built twice.
fn build(row: &Plugin, code: Option<Code>) -> Option<Arc<Loaded>> {
    let manifest: Manifest = serde_json::from_str(&row.manifest).ok()?;
    // A plugin whose code is missing or doesn't compile here isn't loaded at all.
    if manifest.code.is_some() != code.is_some() {
        return None;
    }
    let files: BTreeMap<String, String> = serde_json::from_str(&row.files).ok()?;
    let settings: Vec<Setting> = manifest.settings.iter().map(setting).collect::<Result<_, _>>().ok()?;
    let page_fields: Vec<Setting> = manifest
        .page_fields
        .iter()
        .map(setting)
        .collect::<Result<_, _>>()
        .ok()?;
    let permissions = manifest
        .permissions
        .iter()
        .map(|permission| (Permission::Module(intern(&permission.key)), intern(&permission.label)))
        .collect();
    let blocks = manifest
        .blocks
        .iter()
        .filter_map(|block| {
            Some((
                block.kind.clone(),
                files.get(&format!("blocks/{}.html", block.kind))?.clone(),
            ))
        })
        .collect();
    let translations = files
        .iter()
        .filter_map(|(name, contents)| {
            let locale = name.strip_prefix("lang/")?.strip_suffix(".json")?;
            Some((locale.to_owned(), serde_json::from_str(contents).ok()?))
        })
        .collect();

    let plugin = Arc::new(Loaded {
        id: row.id,
        manifest,
        settings: Box::leak(settings.into_boxed_slice()),
        page_fields: Box::leak(page_fields.into_boxed_slice()),
        permissions,
        blocks,
        translations,
        code,
    });
    let mut built = BUILT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    built.insert((row.id, row.digest.clone()), plugin.clone());
    Some(plugin)
}

/// A setting a manifest declares, as the kernel's settings form and checks read it. Its strings
/// are kept for good, so only a plugin that's built (once per package) comes here.
pub fn setting(def: &SettingDef) -> Result<Setting, String> {
    let kind = kind(def, |options| {
        let options: Vec<(&'static str, &'static str)> = options
            .iter()
            .map(|option| (intern(&option.value), intern(&option.label)))
            .collect();
        Box::leak(options.into_boxed_slice())
    })?;
    let default = stored_default(def, kind)?;
    Ok(Setting {
        key: intern(&def.key),
        label: intern(&def.label),
        help: def.help.as_deref().map(intern),
        kind,
        default: intern(&default),
        destination: false,
    })
}

/// Whether [`setting`] would accept `def`, keeping none of its strings: every upload is checked,
/// including those that are then refused.
pub fn check_setting(def: &SettingDef) -> Result<(), String> {
    stored_default(def, kind(def, |_| &[])?).map(|_| ())
}

/// The kind `def` declares; a choice's options come from `options`.
fn kind(
    def: &SettingDef,
    options: impl FnOnce(&[ChoiceDef]) -> &'static [(&'static str, &'static str)],
) -> Result<Kind, String> {
    let number = |value: Option<i64>, fallback: i64| value.unwrap_or(fallback);
    Ok(match def.kind.as_str() {
        "text" => Kind::Text {
            max: number(def.max, 255).clamp(1, 2000) as usize,
        },
        "long_text" => Kind::LongText {
            max: number(def.max, 5000).clamp(1, 20_000) as usize,
        },
        "toggle" => Kind::Toggle,
        "number" => {
            let (Some(min), Some(max)) = (def.min, def.max) else {
                return Err("a number needs a min and a max.".into());
            };
            if min > max {
                return Err("min is above max.".into());
            }
            Kind::Number { min, max }
        }
        "choice" => {
            if def.options.is_empty() || def.options.len() > 50 {
                return Err("a choice needs 1 to 50 options.".into());
            }
            Kind::Choice {
                options: options(&def.options),
            }
        }
        other => {
            return Err(format!(
                "\"{other}\" isn't a kind: use text, long_text, toggle, number or choice."
            ));
        }
    })
}

/// The default `def` declares (or the kind's own), as it's stored.
fn stored_default(def: &SettingDef, kind: Kind) -> Result<String, String> {
    let default = match &def.default {
        None => match kind {
            Kind::Toggle => Value::Bool(false),
            Kind::Number { min, .. } => Value::from(min),
            Kind::Choice { .. } => Value::String(def.options[0].value.clone()),
            _ => Value::String(String::new()),
        },
        Some(value) => value.clone(),
    };
    let invalid = || "its default isn't a value it accepts.".to_owned();
    if let Kind::Choice { .. } = kind {
        // Against the manifest's options, which a check doesn't keep.
        return default
            .as_str()
            .filter(|chosen| def.options.iter().any(|option| option.value == *chosen))
            .map(str::to_owned)
            .ok_or_else(invalid);
    }
    let unnamed = Setting {
        key: "",
        label: "",
        help: None,
        kind,
        default: "",
        destination: false,
    };
    unnamed.accept(&default).map_err(|_| invalid())
}

static STRINGS: LazyLock<Mutex<std::collections::HashSet<&'static str>>> = LazyLock::new(Default::default);

pub fn intern(text: &str) -> &'static str {
    let mut strings = STRINGS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(existing) = strings.get(text) {
        return existing;
    }
    let leaked: &'static str = Box::leak(text.to_owned().into_boxed_str());
    strings.insert(leaked);
    leaked
}

/// A plugin's string in the current language, falling back to the English.
pub fn translate(plugin: &Loaded, text: &str) -> String {
    let locale = i18n::current();
    plugin.translate(&locale, text).unwrap_or(text).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(json: Value) -> SettingDef {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn checking_a_setting_keeps_none_of_its_strings() {
        let choice = def(serde_json::json!({
            "key": "kept_nowhere", "label": "Kept nowhere", "help": "Not kept", "kind": "choice",
            "options": [{ "value": "never-kept", "label": "Never kept" }],
        }));

        check_setting(&choice).unwrap();

        let strings = STRINGS.lock().unwrap();
        for text in ["kept_nowhere", "Kept nowhere", "Not kept", "never-kept", "Never kept"] {
            assert!(!strings.contains(text), "{text} was kept");
        }
    }

    #[test]
    fn checking_and_building_agree_on_defaults() {
        let options = serde_json::json!([{ "value": "a", "label": "A" }, { "value": "b", "label": "B" }]);
        let cases = [
            (
                serde_json::json!({ "kind": "choice", "options": options, "default": "b" }),
                Some("b"),
            ),
            (serde_json::json!({ "kind": "choice", "options": options }), Some("a")),
            (
                serde_json::json!({ "kind": "choice", "options": options, "default": "c" }),
                None,
            ),
            (
                serde_json::json!({ "kind": "number", "min": 1, "max": 5, "default": 9 }),
                None,
            ),
            (serde_json::json!({ "kind": "toggle", "default": true }), Some("1")),
            (serde_json::json!({ "kind": "text", "max": 3, "default": "long" }), None),
        ];
        for (mut json, stored) in cases {
            json["key"] = "k".into();
            json["label"] = "K".into();
            let declared = def(json);

            assert_eq!(check_setting(&declared).is_ok(), stored.is_some(), "{declared:?}");
            assert_eq!(
                setting(&declared).ok().map(|setting| setting.default),
                stored,
                "{declared:?}"
            );
        }
    }
}
