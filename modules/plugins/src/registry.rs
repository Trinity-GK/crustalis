//! The installed plugins as this application last loaded them, and what the ones switched on for
//! the current site add. Each application keeps its own copy (`Module::configure`); the module's
//! middleware reloads it when it's older than [`POLL_SECONDS`], so a plugin switched on in the
//! admin reaches every site process within seconds.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant};

use serde_json::Value;

use cms_kernel::models::Permission;
use cms_kernel::modules::Setting;
use cms_kernel::modules::settings::Kind;
use cms_kernel::support::{i18n, sites};

use crate::models::{Plugin, PluginSite};
use crate::package::{Manifest, SettingDef};

/// How often a process looks for plugins switched on, off or changed elsewhere.
pub const POLL_SECONDS: u64 = 5;

/// One installed plugin, built once per package.
#[derive(Debug)]
pub struct Loaded {
    pub id: u64,
    pub manifest: Manifest,
    pub settings: &'static [Setting],
    pub permissions: Vec<(Permission, &'static str)>,
    /// Block templates by kind.
    pub blocks: HashMap<String, String>,
    /// Translations by locale, then by English text.
    pub translations: HashMap<String, HashMap<String, String>>,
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
    loaded_at: Mutex<Option<Instant>>,
    loading: AtomicBool,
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
        match build(row) {
            Some(plugin) => state.plugins.push(plugin),
            None => tracing::warn!(plugin = row.key, "an installed plugin couldn't be read; skipped"),
        }
    }
    for site in on {
        if let Some(plugin) = state.plugins.iter().find(|plugin| plugin.id == site.plugin_id) {
            let values = Arc::new(plugin.values(site.settings.as_deref()));
            state.active.entry(site.site_id).or_default().push(Active {
                plugin: plugin.clone(),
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
        if let Ok(mut at) = registry.loaded_at.lock() {
            *at = Some(Instant::now());
        }
    });
    Ok(())
}

/// Reloads when the copy is older than [`POLL_SECONDS`]; one request does it while the others
/// carry on with what's held.
pub async fn refresh() {
    let due = with_registry(|registry| {
        let stale = registry
            .loaded_at
            .lock()
            .map(|at| at.is_none_or(|at| at.elapsed() >= Duration::from_secs(POLL_SECONDS)))
            .unwrap_or(false);
        stale && !registry.loading.swap(true, Ordering::AcqRel)
    })
    .unwrap_or(false);
    if !due {
        return;
    }
    if let Err(error) = load().await {
        tracing::debug!(%error, "plugins couldn't be loaded");
        // Before `migrate` there's no table; try again later rather than on every request.
        with_registry(|registry| {
            if let Ok(mut at) = registry.loaded_at.lock() {
                *at = Some(Instant::now());
            }
        });
    }
    with_registry(|registry| registry.loading.store(false, Ordering::Release));
}

/// Built once per package (by digest): the strings are leaked so settings and permissions are
/// `'static` like a module's, and an unchanged package is never built twice.
fn build(row: &Plugin) -> Option<Arc<Loaded>> {
    type Built = HashMap<(u64, String), Arc<Loaded>>;
    static BUILT: LazyLock<Mutex<Built>> = LazyLock::new(Default::default);
    let mut built = BUILT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(plugin) = built.get(&(row.id, row.digest.clone())) {
        return Some(plugin.clone());
    }

    let manifest: Manifest = serde_json::from_str(&row.manifest).ok()?;
    let files: BTreeMap<String, String> = serde_json::from_str(&row.files).ok()?;
    let settings: Vec<Setting> = manifest.settings.iter().map(setting).collect::<Result<_, _>>().ok()?;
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
        permissions,
        blocks,
        translations,
    });
    built.insert((row.id, row.digest.clone()), plugin.clone());
    Some(plugin)
}

/// A setting a manifest declares, as the kernel's settings form and checks read it.
pub fn setting(def: &SettingDef) -> Result<Setting, String> {
    let number = |value: Option<i64>, fallback: i64| value.unwrap_or(fallback);
    let kind = match def.kind.as_str() {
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
            let options: Vec<(&'static str, &'static str)> = def
                .options
                .iter()
                .map(|option| (intern(&option.value), intern(&option.label)))
                .collect();
            Kind::Choice {
                options: Box::leak(options.into_boxed_slice()),
            }
        }
        other => {
            return Err(format!(
                "\"{other}\" isn't a kind: use text, long_text, toggle, number or choice."
            ));
        }
    };

    let mut setting = Setting {
        key: intern(&def.key),
        label: intern(&def.label),
        help: def.help.as_deref().map(intern),
        kind,
        default: "",
    };
    let default = match &def.default {
        None => match kind {
            Kind::Toggle => Value::Bool(false),
            Kind::Number { min, .. } => Value::from(min),
            Kind::Choice { options } => Value::String(options[0].0.to_owned()),
            _ => Value::String(String::new()),
        },
        Some(value) => value.clone(),
    };
    setting.default = intern(
        &setting
            .accept(&default)
            .map_err(|_| "its default isn't a value it accepts.")?,
    );
    Ok(setting)
}

fn intern(text: &str) -> &'static str {
    static STRINGS: LazyLock<Mutex<std::collections::HashSet<&'static str>>> = LazyLock::new(Default::default);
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
