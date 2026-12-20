//! A `.cmsplugin` package: a zip holding `plugin.json`, a template per block in
//! `blocks/<kind>.html`, translations in `lang/<locale>.json`, optionally its code as a WebAssembly
//! component in `plugin.wasm` and, unless unsigned packages are allowed, `signature.json`. Nothing
//! else may be in it. See docs/features/plugins.md.

use std::collections::BTreeMap;
use std::io::{Read, Write};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use cms_kernel::models::Permission;

/// The most a package may weigh, and each file in it once unpacked (`plugin.wasm` may be larger).
/// The plugin API's version, which a plugin's `cms` range is checked against. It goes up with each
/// release that adds to what plugins can do, and its major only when that breaks plugins: CMS 2.0
/// changed the module API, not this one, so it stayed 1.x. make-plugin.mjs reads it from here.
pub const PLUGIN_API: &str = "1.10.0";

pub const MAX_PACKAGE_BYTES: usize = 5 * 1024 * 1024;
const MAX_FILE_BYTES: u64 = 256 * 1024;
const MAX_CODE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_FILES: usize = 100;

/// Names a plugin may not take: they'd read as the core's or a module's.
const RESERVED: &[&str] = &[
    "admin", "api", "cms", "core", "kernel", "plugin", "plugins", "site", "system",
];

/// What a plugin adds, as its `plugin.json` declares it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Lowercase letters, digits and `-`, starting with a letter: the prefix of its permissions and blocks.
    pub id: String,
    pub name: String,
    pub version: String,
    /// The CMS versions it works with, such as `>=1.6, <2`.
    pub cms: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub permissions: Vec<PermissionDef>,
    #[serde(default)]
    pub settings: Vec<SettingDef>,
    /// Fields on every page of the sites it's on, in a section of the page form under its name.
    #[serde(default)]
    pub page_fields: Vec<SettingDef>,
    #[serde(default)]
    pub blocks: Vec<BlockDef>,
    #[serde(default)]
    pub nav: Vec<NavDef>,
    /// Origins the site's pages may load from while the plugin is on (images, frames, fonts, requests).
    #[serde(default)]
    pub csp: CspDef,
    /// What its `plugin.wasm` does and may use; required with code, refused without.
    #[serde(default)]
    pub code: Option<CodeDef>,
}

/// What a plugin's code does and what it may use, for the admin to review before switching it on.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeDef {
    /// What the host gives it beyond logging, the site and its settings: `records`, `content`
    /// (reading published pages) and `http` (requests to `hosts`).
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// The hosts `http` may reach, such as `api.example.com`.
    #[serde(default)]
    pub hosts: Vec<String>,
    /// Whether it answers requests to `/plugins/{id}/…`.
    #[serde(default)]
    pub routes: bool,
    /// Whether it checks drafts before they're published.
    #[serde(default)]
    pub checks: bool,
    /// `hourly` and `daily`: when it runs on its own.
    #[serde(default)]
    pub schedule: Vec<String>,
    /// AI tools it offers through `plugins_call`.
    #[serde(default)]
    pub tools: Vec<ToolDef>,
    /// The events it hears, from [`EVENTS`].
    #[serde(default)]
    pub events: Vec<String>,
    /// Its admin screens, each a sidebar link to `/admin/plugins/{id}/screens{path}`.
    #[serde(default)]
    pub screens: Vec<ScreenDef>,
    /// Whether it shows a card on the admin's overview, and to whom.
    #[serde(default)]
    pub dashboard: Option<CardDef>,
    /// Whether it shows a section under live pages on the site.
    #[serde(default)]
    pub section: bool,
    /// Who it may email, with the `mail` capability.
    #[serde(default)]
    pub mail: Option<MailDef>,
}

/// The recipients a plugin's email may go to, from [`RECIPIENTS`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailDef {
    #[serde(default)]
    pub to: Vec<String>,
}

/// The kinds of recipient a plugin may declare. `address` needs `mail-anyone`.
pub const RECIPIENTS: &[&str] = &["user", "staff", "person", "setting", "audience", "address"];

/// One of a plugin's admin screens: everything under its path, unless a longer one claims it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenDef {
    /// Empty for `/admin/plugins/{id}/screens`, or `/events` and the like.
    #[serde(default)]
    pub path: String,
    pub label: String,
    #[serde(default)]
    pub icon: Option<String>,
    /// `settings` or `system` to file its sidebar link under that group.
    #[serde(default)]
    pub under: Option<String>,
    /// Only staff with it may open the screen; without one, anyone who can open the admin.
    #[serde(default)]
    pub permission: Option<String>,
}

/// A plugin's overview card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardDef {
    /// Only staff with it see the card.
    #[serde(default)]
    pub permission: Option<String>,
}

/// One AI tool a plugin's code answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolDef {
    /// Lowercase letters, digits and `_`.
    pub name: String,
    pub description: String,
    /// The JSON Schema of its arguments.
    #[serde(default)]
    pub input: Option<serde_json::Value>,
    /// Only people who hold it may call it; one of the plugin's own permissions or a core one.
    #[serde(default)]
    pub permission: Option<String>,
}

/// The events a plugin's code can hear, each with the capability it needs: `content` for pages
/// (created, saved, deleted, or went live: published now, or its scheduled time came) and sent
/// campaigns; `people` for events about a person, who reaches the plugin as an opaque token
/// (docs/features/plugins.md#events).
pub const EVENTS: &[(&str, &str)] = &[
    ("page.created", "content"),
    ("page.updated", "content"),
    ("page.deleted", "content"),
    ("page.went_live", "content"),
    ("newsletter.campaign_sent", "content"),
    ("comment.created", "people"),
    ("comment.approved", "people"),
    ("contact.received", "people"),
    ("form.submitted", "people"),
    ("user.registered", "people"),
    ("user.verified", "people"),
    ("newsletter.confirmed", "people"),
    ("newsletter.unsubscribed", "people"),
];

/// The capability hearing `event` needs, if it's an event.
pub fn event_capability(event: &str) -> Option<&'static str> {
    EVENTS
        .iter()
        .find(|(name, _)| *name == event)
        .map(|(_, capability)| *capability)
}

/// The capabilities a plugin's code may ask for.
pub const CAPABILITIES: &[&str] = &[
    "records",
    "content",
    "people",
    "http",
    "write",
    "mail",
    "mail-anyone",
    "defer",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermissionDef {
    /// `<id>.<what>`.
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingDef {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub help: Option<String>,
    /// `text`, `long_text`, `toggle`, `number` or `choice`.
    pub kind: String,
    #[serde(default)]
    pub default: Option<serde_json::Value>,
    #[serde(default)]
    pub min: Option<i64>,
    #[serde(default)]
    pub max: Option<i64>,
    #[serde(default)]
    pub options: Vec<ChoiceDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceDef {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockDef {
    /// The fence name: the plugin's id, or `<id>-<what>`.
    pub kind: String,
    /// What authors see it called.
    pub label: String,
    /// An example of the fence's lines, shown to authors.
    #[serde(default)]
    pub example: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavDef {
    pub label: String,
    /// A path on this site (`/…`) or an `https://` address.
    pub url: String,
    #[serde(default)]
    pub icon: Option<String>,
    /// Shown only to staff with this permission.
    #[serde(default)]
    pub permission: Option<String>,
    /// `settings` or `system` to file it under that group.
    #[serde(default)]
    pub under: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CspDef {
    #[serde(default)]
    pub img: Vec<String>,
    #[serde(default)]
    pub frame: Vec<String>,
    #[serde(default)]
    pub font: Vec<String>,
    #[serde(default)]
    pub connect: Vec<String>,
}

/// A package that passed every check.
#[derive(Debug, Clone)]
pub struct Package {
    pub manifest: Manifest,
    /// The block templates and translations, by their path in the package.
    pub files: BTreeMap<String, String>,
    /// `plugin.wasm`, checked to be a component the CMS can run.
    pub code: Option<Vec<u8>>,
    /// SHA-256 of the signed file list.
    pub digest: String,
    /// The trusted key that signed it, base64, or `None` when unsigned packages are allowed.
    pub signed_by: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignatureFile {
    key: String,
    signature: String,
}

/// Reads and checks a package. `trusted` are the keys whose signatures are accepted.
pub fn read(bytes: &[u8], trusted: &[String], allow_unsigned: bool) -> Result<Package, String> {
    if bytes.len() > MAX_PACKAGE_BYTES {
        return Err("The package is larger than 5 MB.".into());
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| "This isn't a plugin package.")?;
    if archive.len() > MAX_FILES {
        return Err("The package has too many files.".into());
    }

    let mut raw: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|_| "This isn't a plugin package.")?;
        if entry.is_dir() {
            continue;
        }
        let name = entry
            .name()
            .map(|name| name.to_string())
            .map_err(|_| "This isn't a plugin package.")?;
        if !is_allowed_path(&name) {
            return Err(format!("The package has a file plugins can't contain: {name}"));
        }
        let most = if name == "plugin.wasm" {
            MAX_CODE_BYTES
        } else {
            MAX_FILE_BYTES
        };
        let mut contents = Vec::new();
        entry
            .take(most + 1)
            .read_to_end(&mut contents)
            .map_err(|_| "This isn't a plugin package.")?;
        if contents.len() as u64 > most {
            return Err(format!("{name} is larger than {} KB.", most / 1024));
        }
        raw.insert(name, contents);
    }

    let signature = raw.remove("signature.json");
    let listing = listing(&raw);
    let signed_by = match signature {
        Some(file) => Some(verify(&listing, &file, trusted)?),
        None if allow_unsigned => None,
        None => return Err("The package isn't signed. Only signed plugins can be installed.".into()),
    };

    let manifest: Manifest = match raw.get("plugin.json") {
        Some(json) => serde_json::from_slice(json).map_err(|error| format!("plugin.json can't be read: {error}"))?,
        None => return Err("The package has no plugin.json.".into()),
    };
    let code = raw.remove("plugin.wasm");
    let mut files = BTreeMap::new();
    for (name, contents) in raw {
        if name == "plugin.json" {
            continue;
        }
        let text = String::from_utf8(contents).map_err(|_| format!("{name} isn't UTF-8 text."))?;
        files.insert(name, text);
    }
    check(&manifest, &files, code.is_some())?;
    if let Some(code) = &code {
        crate::runtime::compile(code)?;
    }

    Ok(Package {
        manifest,
        files,
        code,
        digest: hex(&Sha256::digest(listing.as_bytes())),
        signed_by,
    })
}

/// What's signed: `<sha256>  <path>` for each file but the signature, in path order.
pub fn listing(files: &BTreeMap<String, Vec<u8>>) -> String {
    files
        .iter()
        .map(|(name, contents)| format!("{}  {name}\n", hex(&Sha256::digest(contents))))
        .collect()
}

/// A new signing key pair, base64: the secret to sign packages with, and the public key sites
/// trust (`PLUGINS_TRUSTED_KEYS`).
pub fn keygen() -> Result<(String, String), String> {
    let mut secret = [0u8; 32];
    getrandom::fill(&mut secret).map_err(|error| error.to_string())?;
    let key = SigningKey::from_bytes(&secret);
    Ok((BASE64.encode(secret), BASE64.encode(key.verifying_key().to_bytes())))
}

/// The public key of a base64 secret key, for `PLUGINS_TRUSTED_KEYS`.
pub fn public_key(secret: &str) -> Option<String> {
    let secret: [u8; 32] = BASE64.decode(secret.trim()).ok()?.try_into().ok()?;
    Some(BASE64.encode(SigningKey::from_bytes(&secret).verifying_key().to_bytes()))
}

/// A package of `files` (by path, without `signature.json`), signed with `secret` when given.
pub fn pack(files: &BTreeMap<String, Vec<u8>>, secret: Option<&str>) -> Result<Vec<u8>, String> {
    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    let mut add = |name: &str, contents: &[u8]| -> Result<(), String> {
        archive.start_file(name, options).map_err(|error| error.to_string())?;
        archive.write_all(contents).map_err(|error| error.to_string())
    };
    for (name, contents) in files {
        add(name, contents)?;
    }
    if let Some(secret) = secret {
        let secret: [u8; 32] = BASE64
            .decode(secret.trim())
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or("The signing key isn't a base64 ed25519 secret key.")?;
        let key = SigningKey::from_bytes(&secret);
        let signature = key.sign(listing(files).as_bytes());
        let file = serde_json::json!({
            "key": BASE64.encode(key.verifying_key().to_bytes()),
            "signature": BASE64.encode(signature.to_bytes()),
        });
        add("signature.json", file.to_string().as_bytes())?;
    }
    Ok(archive.finish().map_err(|error| error.to_string())?.into_inner())
}

/// A plugin's code as a component: what `cargo build --target wasm32-unknown-unknown` makes with
/// the SDK is a core module carrying its interface, which this wraps; a component stays as it is.
pub fn componentize(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    const CORE_MODULE: [u8; 8] = [0, b'a', b's', b'm', 1, 0, 0, 0];
    if !bytes.starts_with(&CORE_MODULE) {
        return Ok(bytes);
    }
    // wit-component reads sections without checking they fit in the file, and panics on a cut-off one.
    wasmparser::Validator::new_with_features(wasmparser::WasmFeatures::all())
        .validate_all(&bytes)
        .map_err(|error| format!("it isn't a valid WebAssembly module: {error}"))?;
    wit_component::ComponentEncoder::default()
        .module(&bytes)
        .and_then(|encoder| encoder.validate(true).encode())
        .map_err(|error| format!("it can't be made into a component: {error:#}"))
}

/// The key a package says it's signed with, unchecked.
pub fn signer(bytes: &[u8]) -> Option<String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut file = archive.by_name("signature.json").ok()?;
    let mut contents = Vec::new();
    file.read_to_end(&mut contents).ok()?;
    let file: SignatureFile = serde_json::from_slice(&contents).ok()?;
    Some(file.key)
}

fn verify(listing: &str, file: &[u8], trusted: &[String]) -> Result<String, String> {
    let file: SignatureFile = serde_json::from_slice(file).map_err(|_| "signature.json can't be read.")?;
    let key = file.key.trim();
    if !trusted.iter().any(|trusted| trusted.trim() == key) {
        return Err("The package is signed with a key this site doesn't trust (PLUGINS_TRUSTED_KEYS).".into());
    }
    let invalid = || "The package's signature doesn't match its files.".to_owned();
    let key_bytes: [u8; 32] = BASE64
        .decode(key)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(invalid)?;
    let signature: [u8; 64] = BASE64
        .decode(file.signature.trim())
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(invalid)?;
    VerifyingKey::from_bytes(&key_bytes)
        .map_err(|_| invalid())?
        .verify_strict(listing.as_bytes(), &Signature::from_bytes(&signature))
        .map_err(|_| invalid())?;
    Ok(key.to_owned())
}

fn is_allowed_path(name: &str) -> bool {
    let simple = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    };
    match name.split('/').collect::<Vec<_>>().as_slice() {
        ["plugin.json"] | ["signature.json"] | ["plugin.wasm"] => true,
        ["blocks", file] => file.strip_suffix(".html").is_some_and(simple),
        ["lang", file] => file.strip_suffix(".json").is_some_and(is_locale),
        _ => false,
    }
}

fn is_locale(code: &str) -> bool {
    let mut parts = code.split('-');
    let language = parts.next().unwrap_or_default();
    let region = parts.next();
    (2..=3).contains(&language.len())
        && language.chars().all(|c| c.is_ascii_lowercase())
        && region.is_none_or(|region| region.len() == 2 && region.chars().all(|c| c.is_ascii_uppercase()))
        && parts.next().is_none()
}

fn is_name(text: &str, most: usize) -> bool {
    let text = text.trim();
    !text.is_empty() && text.chars().count() <= most
}

/// Everything a manifest declares, checked against the core and the installed modules.
pub fn check(manifest: &Manifest, files: &BTreeMap<String, String>, has_code: bool) -> Result<(), String> {
    let id = manifest.id.as_str();
    let valid_id = (2..=40).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.ends_with('-');
    if !valid_id {
        return Err(
            "The plugin's id must be 2 to 40 lowercase letters, digits and dashes, starting with a letter.".into(),
        );
    }
    let prefix = format!("{id}.");
    let taken = RESERVED.contains(&id)
        || cms_kernel::modules::installed()
            .iter()
            .any(|module| module.name() == id || module.name().replace('_', "-") == id)
        || Permission::CORE
            .iter()
            .any(|permission| permission.key().starts_with(&prefix))
        || cms_kernel::modules::permissions()
            .iter()
            .any(|declared| declared.permission.key().starts_with(&prefix));
    if taken {
        return Err(format!("The id \"{id}\" belongs to the CMS or one of its modules."));
    }
    if !is_name(&manifest.name, 80) || !is_name(&manifest.version, 40) || manifest.description.chars().count() > 500 {
        return Err(
            "The plugin needs a name (up to 80 characters), a version, and a description of at most 500.".into(),
        );
    }
    if manifest.author.chars().count() > 120 {
        return Err("The author is longer than 120 characters.".into());
    }
    if let Some(homepage) = &manifest.homepage
        && (!homepage.starts_with("https://") || homepage.len() > 500)
    {
        return Err("The homepage must be an https:// address.".into());
    }
    semver::Version::parse(&manifest.version).map_err(|_| "The version must be a semantic version, such as 1.0.0.")?;
    let range = semver::VersionReq::parse(&manifest.cms)
        .map_err(|_| "\"cms\" must be a version range, such as \">=1.6, <2\".")?;
    let running = semver::Version::parse(PLUGIN_API).expect("the plugin API has a semantic version");
    if !range.matches(&running) {
        return Err(format!(
            "The plugin needs plugin API {}; this CMS offers {running}.",
            manifest.cms
        ));
    }

    match (&manifest.code, has_code) {
        (Some(code), true) => check_code(manifest, code)?,
        (None, false) => {}
        (Some(_), false) => return Err("plugin.json describes code, but the package has no plugin.wasm.".into()),
        (None, true) => return Err("The package has plugin.wasm, but plugin.json has no \"code\" for it.".into()),
    }

    if manifest.permissions.len() > 20 {
        return Err("A plugin can add at most 20 permissions.".into());
    }
    for (index, permission) in manifest.permissions.iter().enumerate() {
        let what = permission.key.strip_prefix(&prefix).unwrap_or_default();
        let valid = !what.is_empty()
            && what.len() <= 40
            && what
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
            && !manifest.permissions[..index]
                .iter()
                .any(|other| other.key == permission.key);
        if !valid || !is_name(&permission.label, 80) {
            return Err(format!(
                "Permission \"{}\" must be named \"{id}.<what>\", once, with a label.",
                permission.key
            ));
        }
    }

    check_settings(&manifest.settings, "settings", "Setting")?;
    check_settings(&manifest.page_fields, "page fields", "Page field")?;

    if manifest.blocks.len() > 20 {
        return Err("A plugin can add at most 20 blocks.".into());
    }
    for (index, block) in manifest.blocks.iter().enumerate() {
        let kind = block.kind.as_str();
        let named = kind == id
            || kind
                .strip_prefix(id)
                .is_some_and(|rest| rest.starts_with('-') && rest.len() > 1);
        let taken = cms_module_pages::support::blocks::KINDS.contains(&kind)
            || cms_module_pages::hooks::block(kind).is_some()
            || manifest.blocks[..index].iter().any(|other| other.kind == kind);
        if !named || taken || kind.len() > 60 || !is_name(&block.label, 60) || block.example.len() > 2000 {
            return Err(format!(
                "Block \"{kind}\" must be named \"{id}\" or \"{id}-<what>\", once, with a label."
            ));
        }
        match files.get(&format!("blocks/{kind}.html")) {
            Some(template) => {
                crate::template::check(template).map_err(|message| format!("blocks/{kind}.html: {message}"))?
            }
            // Its code renders it.
            None if has_code => {}
            None => return Err(format!("Block \"{kind}\" has no template, blocks/{kind}.html.")),
        }
    }
    for name in files.keys().filter(|name| name.starts_with("blocks/")) {
        if !manifest
            .blocks
            .iter()
            .any(|block| format!("blocks/{}.html", block.kind) == *name)
        {
            return Err(format!("{name} isn't a block plugin.json declares."));
        }
    }

    if manifest.nav.len() > 10 {
        return Err("A plugin can add at most 10 sidebar links.".into());
    }
    for link in &manifest.nav {
        let url_ok = (link.url.starts_with('/') && !link.url.starts_with("//") || link.url.starts_with("https://"))
            && link.url.len() <= 500
            && !link.url.chars().any(char::is_whitespace);
        let icon_ok = link.icon.as_deref().is_none_or(is_icon);
        let under_ok = link
            .under
            .as_deref()
            .is_none_or(|under| matches!(under, "settings" | "system"));
        let permission_ok = link.permission.as_ref().is_none_or(|key| {
            manifest.permissions.iter().any(|own| own.key == *key) || Permission::from_key(key).is_some()
        });
        if !is_name(&link.label, 40) || !url_ok || !icon_ok || !under_ok || !permission_ok {
            return Err(format!(
                "Sidebar link \"{}\" needs a label, a /path or https:// address, an icon from the content type icons, \"settings\" or \"system\" to go under, and a permission that exists.",
                link.label
            ));
        }
    }

    let origins = [
        &manifest.csp.img,
        &manifest.csp.frame,
        &manifest.csp.font,
        &manifest.csp.connect,
    ];
    if origins.iter().map(|list| list.len()).sum::<usize>() > 20 {
        return Err("A plugin can allow at most 20 origins.".into());
    }
    if let Some(origin) = origins
        .iter()
        .flat_map(|list| list.iter())
        .find(|origin| !cms_kernel::modules::is_https_origin(origin))
    {
        return Err(format!(
            "\"{origin}\" isn't an origin the security policy accepts: https://host, https://host:port or https://*.domain.tld."
        ));
    }

    for (name, contents) in files.iter().filter(|(name, _)| name.starts_with("lang/")) {
        let strings: BTreeMap<String, String> =
            serde_json::from_str(contents).map_err(|_| format!("{name} must be an object of strings."))?;
        if strings.len() > 500
            || strings
                .iter()
                .any(|(source, target)| source.len() > 500 || target.len() > 1000)
        {
            return Err(format!("{name} has more than 500 strings, or one that's too long."));
        }
    }

    Ok(())
}

fn check_code(manifest: &Manifest, code: &CodeDef) -> Result<(), String> {
    if let Some(unknown) = code
        .capabilities
        .iter()
        .find(|capability| !CAPABILITIES.contains(&capability.as_str()))
    {
        return Err(format!(
            "\"{unknown}\" isn't a capability: use {}.",
            CAPABILITIES.join(", ")
        ));
    }
    let asks_http = code.capabilities.iter().any(|capability| capability == "http");
    if asks_http == code.hosts.is_empty() {
        return Err("The http capability needs the hosts it may reach, and hosts need the http capability.".into());
    }
    if code.hosts.len() > 10 {
        return Err("A plugin can reach at most 10 hosts.".into());
    }
    for host in &code.hosts {
        let valid = (1..=253).contains(&host.len())
            && host.contains('.')
            && host.split('.').all(|label| {
                !label.is_empty()
                    && label
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            })
            && url::Url::parse(&format!("https://{host}/"))
                .is_ok_and(|url| cms_kernel::support::public_urls::check_host(&url).is_ok());
        if !valid {
            return Err(format!("\"{host}\" isn't a public host name, such as api.example.com."));
        }
    }
    if let Some(name) = code
        .schedule
        .iter()
        .find(|name| !matches!(name.as_str(), "hourly" | "daily"))
    {
        return Err(format!("\"{name}\" isn't a schedule: use hourly or daily."));
    }
    if code.tools.len() > 10 {
        return Err("A plugin can offer at most 10 tools.".into());
    }
    for (index, tool) in code.tools.iter().enumerate() {
        let valid = (1..=40).contains(&tool.name.len())
            && tool.name.starts_with(|c: char| c.is_ascii_lowercase())
            && tool
                .name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            && !code.tools[..index].iter().any(|other| other.name == tool.name)
            && is_name(&tool.description, 500)
            && tool.input.as_ref().is_none_or(serde_json::Value::is_object)
            && tool.permission.as_ref().is_none_or(|key| {
                manifest.permissions.iter().any(|own| own.key == *key) || Permission::from_key(key).is_some()
            });
        if !valid {
            return Err(format!(
                "Tool \"{}\" needs a unique lowercase name, a description, an object schema and a permission that exists.",
                tool.name
            ));
        }
    }

    let asks = |capability: &str| code.capabilities.iter().any(|own| own == capability);
    let to = code.mail.as_ref().map(|mail| mail.to.as_slice()).unwrap_or_default();
    if asks("mail") == to.is_empty() {
        return Err("The mail capability needs \"mail\": { \"to\": [...] }, the recipients it may email, and recipients need the mail capability.".into());
    }
    for (index, kind) in to.iter().enumerate() {
        if !RECIPIENTS.contains(&kind.as_str()) || to[..index].contains(kind) {
            return Err(format!(
                "\"{kind}\" isn't a kind of recipient: use {}.",
                RECIPIENTS.join(", ")
            ));
        }
    }
    if asks("mail-anyone") != to.iter().any(|kind| kind == "address") {
        return Err(
            "Emailing any address needs both the mail-anyone capability and \"address\" among the recipients.".into(),
        );
    }

    for (index, event) in code.events.iter().enumerate() {
        let Some(needs) = event_capability(event).filter(|_| !code.events[..index].contains(event)) else {
            let names: Vec<&str> = EVENTS.iter().map(|(name, _)| *name).collect();
            return Err(format!(
                "\"{event}\" isn't an event a plugin can hear: {}.",
                names.join(", ")
            ));
        };
        if !code.capabilities.iter().any(|capability| capability == needs) {
            return Err(match needs {
                "people" => "Hearing events about people needs the people capability.",
                _ => "Hearing page and campaign events needs the content capability.",
            }
            .into());
        }
    }

    let permission_ok = |key: &Option<String>| {
        key.as_ref().is_none_or(|key| {
            manifest.permissions.iter().any(|own| own.key == *key) || Permission::from_key(key).is_some()
        })
    };
    if code.screens.len() > 10 {
        return Err("A plugin can add at most 10 admin screens.".into());
    }
    for (index, screen) in code.screens.iter().enumerate() {
        let path_ok = !screen.path.contains('?')
            && crate::screen::path(&screen.path).is_ok()
            && !code.screens[..index].iter().any(|other| other.path == screen.path);
        let icon_ok = screen.icon.as_deref().is_none_or(is_icon);
        let under_ok = screen
            .under
            .as_deref()
            .is_none_or(|under| matches!(under, "settings" | "system"));
        if !path_ok || !is_name(&screen.label, 40) || !icon_ok || !under_ok || !permission_ok(&screen.permission) {
            return Err(format!(
                "Admin screen \"{}\" needs a unique path such as /events (or empty), a label, an icon from the content type icons, \"settings\" or \"system\" to go under, and a permission that exists.",
                screen.label
            ));
        }
    }
    if let Some(card) = &code.dashboard
        && !permission_ok(&card.permission)
    {
        return Err("The dashboard card's permission doesn't exist.".into());
    }
    Ok(())
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// One of the icons every admin build bundles, the same as content types may use, since an icon
/// the build didn't see would be fetched at runtime and blocked by the admin's CSP.
fn is_icon(icon: &str) -> bool {
    cms_module_pages::support::content_model::ICONS.contains(&icon)
}

/// Settings and page fields: at most 30, each with a unique lowercase key, a label, short help and
/// a kind the kernel's forms know.
fn check_settings(settings: &[SettingDef], plural: &str, singular: &str) -> Result<(), String> {
    if settings.len() > 30 {
        return Err(format!("A plugin can have at most 30 {plural}."));
    }
    for (index, setting) in settings.iter().enumerate() {
        let valid_key = (1..=40).contains(&setting.key.len())
            && setting.key.starts_with(|c: char| c.is_ascii_lowercase())
            && setting
                .key
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            && !settings[..index].iter().any(|other| other.key == setting.key);
        if !valid_key
            || !is_name(&setting.label, 80)
            || setting.help.as_ref().is_some_and(|help| help.chars().count() > 300)
        {
            return Err(format!(
                "{singular} \"{}\" needs a unique lowercase key, a label and help of at most 300 characters.",
                setting.key
            ));
        }
        crate::registry::check_setting(setting)
            .map_err(|message| format!("{singular} \"{}\": {message}", setting.key))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::componentize;

    #[test]
    fn a_cut_off_module_is_refused_not_a_crash() {
        let wasm = include_bytes!("../tests/fixtures/greedy-1.0.0.wasm");

        let error = componentize(wasm[..wasm.len() / 2].to_vec()).unwrap_err();

        assert!(error.contains("isn't a valid WebAssembly module"), "{error}");
    }
}
