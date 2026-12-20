//! Wires the installed modules into the site. `cms.modules.json` lists them; each is a crate in
//! `modules/<name>/` (`cms-module-<name>`, a dependency in Cargo.toml) with a `module.json` manifest.
//! This checks every manifest (a module made for another CMS version fails the build), then writes
//! the registry `app/lib.rs` hands the kernel and the list `tests/modules.rs` includes. A module with
//! `database/migrations` gets them run with the kernel's, and each installed module sets
//! `cfg(module = "<name>")`. `npm run module:add` and `module:remove`
//! edit the list and the dependencies.

// A build script that can't go on stops the build, which is what a panic here does.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=cms.modules.json");
    println!("cargo::rerun-if-changed=cms.ui.json");
    println!("cargo::rerun-if-changed=Cargo.toml");
    println!("cargo::rerun-if-changed=modules");

    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let version = env::var("CARGO_PKG_VERSION").unwrap();

    let modules = installed(&root).unwrap_or_else(|error| fail(&error));
    // `#[cfg(module = "pages")]` keeps code that needs another module (tests, mostly) out of builds
    // without it: one value per installed module, any module folder a known value.
    let known: Vec<String> = fs::read_dir(root.join("modules"))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.path().join("module.json").is_file())
                .map(|entry| format!("{:?}", entry.file_name().to_string_lossy()))
                .collect()
        })
        .unwrap_or_default();
    println!("cargo::rustc-check-cfg=cfg(module, values({}))", known.join(", "));
    for name in &modules {
        println!("cargo::rustc-cfg=module=\"{name}\"");
    }
    let cargo = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let mut registry = String::from(
        "/// The kernel's module API, and each installed module under its name.\npub mod modules {\n    pub use cms_kernel::modules::*;\n",
    );
    let mut tests = String::new();
    let mut pages: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut migrations = Vec::new();

    for name in &modules {
        let dir = root.join("modules").join(name);
        let manifest = manifest(&dir).unwrap_or_else(|error| fail(&format!("module `{name}`: {error}")));
        if manifest.name != *name {
            fail(&format!(
                "module `{name}`: its module.json is named `{}`",
                manifest.name
            ));
        }
        if !compatible(&manifest.cms, &version) {
            fail(&format!(
                "module `{name}` needs CMS {}, but this is {version}. Update the module or remove it with `npm run module:remove {name}`.",
                manifest.cms
            ));
        }
        for required in &manifest.requires {
            if !modules.contains(required) {
                fail(&format!(
                    "module `{name}` requires `{required}`, which isn't installed. Add it with `npm run module:add {required}`."
                ));
            }
        }
        for conflict in &manifest.conflicts {
            if modules.contains(conflict) {
                fail(&format!(
                    "modules `{name}` and `{conflict}` can't be installed together. Remove one with `npm run module:remove`."
                ));
            }
        }

        if !dir.join("Cargo.toml").is_file() || !dir.join("src/lib.rs").is_file() {
            fail(&format!("module `{name}` needs a Cargo.toml and src/lib.rs"));
        }
        let dependency = format!("cms-module-{name}");
        let listed = cargo.lines().any(|line| {
            line.trim_start()
                .strip_prefix(&dependency)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        });
        if !listed {
            fail(&format!(
                "module `{name}` is in cms.modules.json but not a dependency in Cargo.toml. Add it with `npm run module:add {name}`."
            ));
        }
        writeln!(registry, "    pub use cms_module_{name} as {name};").unwrap();

        if dir.join("database/migrations").is_dir() {
            migrations.push(name.clone());
        }

        let tests_dir = dir.join("tests");
        if tests_dir.is_dir() {
            writeln!(tests, "#[path = {:?}]\nmod {name};", slashes(&tests_dir.join("mod.rs"))).unwrap();
        }

        for bundle in ["site", "admin"] {
            let pages_dir = dir.join("resources/js").join(bundle).join("pages");
            for file in vue_files(&pages_dir) {
                let component = slashes(file.strip_prefix(&pages_dir).unwrap())
                    .trim_end_matches(".vue")
                    .to_owned();
                let entry = slashes(file.strip_prefix(&root).unwrap());
                let core = root
                    .join("resources/js")
                    .join(bundle)
                    .join("pages")
                    .join(format!("{component}.vue"));
                if core.is_file() {
                    fail(&format!(
                        "module `{name}` adds the {bundle} page `{component}`, which the core already has"
                    ));
                }
                if let Some(other) = pages.insert((bundle.to_owned(), component.clone()), entry) {
                    fail(&format!(
                        "module `{name}` adds the {bundle} page `{component}`, already added by {other}"
                    ));
                }
            }
        }
    }

    writeln!(registry, "}}").unwrap();
    for name in &migrations {
        writeln!(
            registry,
            "laravel::db::migrations!(fn {name}_migrations = \"modules/{name}/database/migrations\");"
        )
        .unwrap();
    }

    let list = modules
        .iter()
        .map(|name| format!("&modules::{name}::MODULE"))
        .collect::<Vec<_>>()
        .join(", ");
    writeln!(
        registry,
        "\n/// Each installed module's module.json, for Admin → Modules."
    )
    .unwrap();
    writeln!(registry, "pub const MANIFESTS: &[(&str, &str)] = &[").unwrap();
    for name in &modules {
        let manifest = slashes(&root.join("modules").join(name).join("module.json"));
        writeln!(registry, "    ({name:?}, include_str!({manifest:?})),").unwrap();
    }
    writeln!(registry, "];").unwrap();
    writeln!(registry, "\nconst INSTALLED: &[&dyn modules::Module] = &[{list}];").unwrap();
    writeln!(
        registry,
        "\n/// The Inertia pages modules add: (bundle, component, file for Vite)."
    )
    .unwrap();
    writeln!(registry, "pub const PAGES: &[(&str, &str, &str)] = &[").unwrap();
    for ((bundle, component), entry) in &pages {
        writeln!(registry, "    ({bundle:?}, {component:?}, {entry:?}),").unwrap();
    }
    writeln!(registry, "];").unwrap();

    writeln!(
        registry,
        "
/// The installed modules' migrations, run with the core's."
    )
    .unwrap();
    writeln!(registry, "#[allow(unused_mut, clippy::let_and_return)]").unwrap();
    writeln!(registry, "pub fn migrations() -> laravel::db::Migrations {{").unwrap();
    writeln!(registry, "    let mut all = laravel::db::Migrations::default();").unwrap();
    for name in &migrations {
        writeln!(registry, "    all.add({name}_migrations());").unwrap();
    }
    writeln!(
        registry,
        "    all
}}"
    )
    .unwrap();

    fs::write(out.join("modules.rs"), registry).unwrap();
    fs::write(out.join("module_tests.rs"), tests).unwrap();
}

struct Manifest {
    name: String,
    cms: String,
    requires: Vec<String>,
    conflicts: Vec<String>,
}

/// The newest release that moved features out of the kernel into modules (`KERNEL_LAST_SHRANK` in
/// scripts/lib/upgrades.mjs). A module list written before it would build the site without them.
const KERNEL_LAST_SHRANK: &str = "2.0.0";

fn installed(root: &Path) -> Result<Vec<String>, String> {
    let path = root.join("cms.modules.json");
    let source = fs::read_to_string(&path).map_err(|error| format!("can't read cms.modules.json: {error}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&source).map_err(|error| format!("cms.modules.json isn't valid JSON: {error}"))?;
    if is_before(json["cms_version"].as_str().unwrap_or("0.0.0"), KERNEL_LAST_SHRANK) {
        return Err(format!(
            "cms.modules.json is from before CMS {KERNEL_LAST_SHRANK}, which made the admin panel, the account pages, \
             pages and the media library modules. Run `npm run module:list` to install the ones this site had built in, \
             then build again (docs/upgrading.md)."
        ));
    }
    let names = json["modules"]
        .as_array()
        .ok_or("cms.modules.json needs a `modules` list")?
        .iter()
        .map(|name| {
            name.as_str()
                .filter(|name| is_name(name))
                .map(str::to_owned)
                .ok_or_else(|| {
                    format!("`{name}` in cms.modules.json isn't a module name (lowercase letters, digits and _, not a Rust keyword)")
                })
        })
        .collect::<Result<Vec<_>, _>>()?;

    for (index, name) in names.iter().enumerate() {
        if names[..index].contains(name) {
            return Err(format!("`{name}` is listed twice in cms.modules.json"));
        }
        if !root.join("modules").join(name).is_dir() {
            return Err(format!(
                "cms.modules.json lists `{name}`, but modules/{name} doesn't exist"
            ));
        }
    }

    Ok(names)
}

fn manifest(dir: &Path) -> Result<Manifest, String> {
    let source =
        fs::read_to_string(dir.join("module.json")).map_err(|error| format!("can't read module.json: {error}"))?;
    let json: serde_json::Value = serde_json::from_str(&source).map_err(|error| format!("module.json: {error}"))?;
    let field = |key: &str| {
        json[key]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("module.json needs a `{key}` string"))
    };

    let names = |key: &str| -> Result<Vec<String>, String> {
        match &json[key] {
            serde_json::Value::Null => Ok(Vec::new()),
            serde_json::Value::Array(items) => items
                .iter()
                .map(|item| {
                    item.as_str()
                        .filter(|name| is_name(name))
                        .map(str::to_owned)
                        .ok_or_else(|| format!("module.json `{key}` lists `{item}`, which isn't a module name"))
                })
                .collect(),
            _ => Err(format!("module.json `{key}` must be a list of module names")),
        }
    };

    Ok(Manifest {
        name: field("name")?,
        cms: field("cms")?,
        requires: names("requires")?,
        conflicts: names("conflicts")?,
    })
}

/// Module names are Rust identifiers and folder names at once.
/// Lowercase letters, digits and `_`, and not a Rust keyword: the registry writes
/// `pub use cms_module_<name> as <name>;` (scripts/lib/modules.mjs checks the same).
fn is_name(name: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate", "do", "dyn",
        "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "macro",
        "match", "mod", "move", "mut", "override", "priv", "pub", "ref", "return", "self", "static", "struct", "super",
        "trait", "true", "try", "type", "typeof", "union", "unsafe", "unsized", "use", "virtual", "where", "while",
        "yield",
    ];
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !KEYWORDS.contains(&name)
}

/// Whether `version` meets every comparison in `range`, such as `>=1.0.0, <2.0.0` (the same rules
/// as resources/js/vite/modules.ts).
fn compatible(range: &str, version: &str) -> bool {
    let Some(version) = parse(version) else {
        return false;
    };

    range.split(',').map(str::trim).all(|comparison| {
        let (operator, wanted) = match comparison {
            c if c.starts_with(">=") => (">=", &c[2..]),
            c if c.starts_with("<=") => ("<=", &c[2..]),
            c if c.starts_with('>') => (">", &c[1..]),
            c if c.starts_with('<') => ("<", &c[1..]),
            c if c.starts_with('=') => ("=", &c[1..]),
            c => ("=", c),
        };
        let Some(wanted) = parse(wanted.trim()) else {
            return false;
        };

        match operator {
            ">=" => version >= wanted,
            "<=" => version <= wanted,
            ">" => version > wanted,
            "<" => version < wanted,
            _ => version == wanted,
        }
    })
}

fn parse(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version
        .split(['-', '+'])
        .next()?
        .split('.')
        .map(|part| part.parse::<u64>().ok());
    Some((
        parts.next()??,
        parts.next().unwrap_or(Some(0))?,
        parts.next().unwrap_or(Some(0))?,
    ))
}

fn vue_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            files.extend(vue_files(&path));
        } else if path.extension().is_some_and(|extension| extension == "vue") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn fail(message: &str) -> ! {
    eprintln!("error: {message}");
    std::process::exit(1);
}

/// Whether version `a` comes before release `b`; a pre-release (`2.0.0-dev`) counts as its release.
fn is_before(a: &str, b: &str) -> bool {
    let parts = |version: &str| -> Vec<u64> {
        let release = version.split('-').next().unwrap_or_default();
        release.split('.').map(|part| part.parse().unwrap_or(0)).collect()
    };
    let (a, b) = (parts(a), parts(b));
    (0..3)
        .map(|i| (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0)))
        .find(|(x, y)| x != y)
        .is_some_and(|(x, y)| x < y)
}
