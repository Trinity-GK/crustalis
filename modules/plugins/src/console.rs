//! `plugins:keygen` and `plugins:pack`, for people who write plugins. See docs/features/plugins.md.

use std::collections::BTreeMap;
use std::path::Path;

use laravel::console::{Console, command};

use crate::package;

/// Make a key pair for signing plugin packages.
#[command("plugins:keygen")]
pub async fn keygen(console: &mut Console) -> laravel::Result<u8> {
    let (secret, public) = match package::keygen() {
        Ok(keys) => keys,
        Err(error) => {
            console.error(format!("No key was made: {error}"));
            return Ok(1);
        }
    };
    console.info(format!("Public key (sites add it to PLUGINS_TRUSTED_KEYS): {public}"));
    console.warn(format!(
        "Secret key (set PLUGINS_SIGNING_KEY to it when you pack; never share it): {secret}"
    ));
    Ok(0)
}

/// Check a plugin's folder and pack it into a .cmsplugin file, signed with PLUGINS_SIGNING_KEY.
#[command("plugins:pack")]
pub async fn pack(
    /// The folder holding plugin.json, blocks/ and lang/.
    folder: String,
    /// Where to write the package (default: <id>-<version>.cmsplugin here).
    #[arg(long)]
    output: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let folder = Path::new(&folder);
    let mut files = BTreeMap::new();
    if let Ok(contents) = std::fs::read(folder.join("plugin.json")) {
        files.insert("plugin.json".to_owned(), contents);
    }
    for directory in ["blocks", "lang"] {
        let Ok(entries) = std::fs::read_dir(folder.join(directory)) else {
            continue;
        };
        for entry in entries.flatten() {
            if let (Some(name), Ok(contents)) = (entry.file_name().to_str(), std::fs::read(entry.path())) {
                files.insert(format!("{directory}/{name}"), contents);
            }
        }
    }

    let secret = std::env::var("PLUGINS_SIGNING_KEY")
        .ok()
        .filter(|key| !key.trim().is_empty());
    let packed = match package::pack(&files, secret.as_deref()) {
        Ok(bytes) => bytes,
        Err(error) => {
            console.error(error);
            return Ok(1);
        }
    };
    // Read back as a site would, so a mistake shows here rather than at upload.
    let trusted = package::signer(&packed).into_iter().collect::<Vec<_>>();
    let checked = match package::read(&packed, &trusted, secret.is_none()) {
        Ok(package) => package,
        Err(error) => {
            console.error(error);
            return Ok(1);
        }
    };

    let output = output.unwrap_or_else(|| format!("{}-{}.cmsplugin", checked.manifest.id, checked.manifest.version));
    std::fs::write(&output, &packed)?;
    match secret {
        Some(_) => console.info(format!("Wrote {output}, signed.")),
        None => console.warn(format!(
            "Wrote {output}, unsigned: sites only accept it with PLUGINS_ALLOW_UNSIGNED=true. Set PLUGINS_SIGNING_KEY to sign it."
        )),
    }
    Ok(0)
}
