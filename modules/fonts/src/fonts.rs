//! Self-hosted web fonts. `laravel-vite-plugin` downloads the families listed in `vite.config.ts` at
//! build time (no requests to Google at runtime), writes their `@font-face` CSS and a manifest:
//! `public/build/fonts-manifest.json` after a build, `public/fonts-manifest.dev.json` while Vite
//! runs. This reads it, the way Laravel PHP's `@fonts` directive does: the root views inline the
//! font CSS, preload only the fonts in use, and point `--font-body` / `--font-heading` at the families
//! chosen under Admin → Settings → Fonts. Without a manifest (fonts not built yet), pages use system
//! fonts.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use laravel::config::Section;
use serde::{Deserialize, Serialize};

use cms_kernel::config::cms::Cms;
use cms_kernel::modules::settings;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::view;

use crate::FontsEnabled;

/// The settings value meaning "the visitor's system font".
pub const SYSTEM: &str = "system";

#[derive(Debug, Clone, Section)]
pub struct FontsConfig {
    /// Read the manifest from here instead (tests).
    #[env("FONTS_MANIFEST")]
    pub manifest: Option<String>,
}

#[derive(Clone, Deserialize)]
struct Manifest {
    style: Style,
    #[serde(default)]
    preloads: Vec<Preload>,
    #[serde(default)]
    families: BTreeMap<String, Family>,
    /// The built font CSS (`style.file`), read with the manifest.
    #[serde(skip)]
    built_css: Option<String>,
}

#[derive(Clone, Deserialize)]
struct Style {
    file: Option<String>,
    inline: Option<String>,
    /// Each family's `@font-face` rules, by alias.
    #[serde(default, rename = "familyStyles")]
    family_styles: BTreeMap<String, String>,
}

#[derive(Clone, Deserialize)]
struct Preload {
    alias: String,
    file: Option<String>,
    url: Option<String>,
    #[serde(rename = "type")]
    mime: String,
}

#[derive(Clone, Deserialize)]
struct Family {
    family: String,
}

/// A font admins can choose.
#[derive(Clone)]
pub struct FontChoice {
    pub alias: String,
    pub family: String,
}

/// What the root views put in `<head>`.
#[derive(Serialize)]
pub struct FontsHead {
    pub stylesheet: Option<String>,
    pub inline_css: Option<String>,
    pub preloads: Vec<FontPreload>,
    /// CSS custom properties for `:root`, like `--font-body: var(--font-inter);`.
    pub variables: String,
}

#[derive(Serialize)]
pub struct FontPreload {
    pub url: String,
    #[serde(rename = "type")]
    pub mime: String,
}

/// The fonts configured in `vite.config.ts`, for the Settings form.
pub fn available() -> Vec<FontChoice> {
    manifest()
        .map(|manifest| {
            manifest
                .families
                .into_iter()
                .map(|(alias, family)| FontChoice {
                    alias,
                    family: family.family,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The family name of the font `alias` stands for, as its files name it.
pub fn family(alias: &str) -> Option<String> {
    manifest()?.families.remove(alias).map(|family| family.family)
}

/// The built files of `alias`'s family, for drawing text outside a browser (the pdf module): the
/// files its `@font-face` rules load, Basic Latin's first, as each covers part of the alphabet.
pub fn files(alias: &str) -> Vec<std::path::PathBuf> {
    let Some(css) = manifest().and_then(|mut manifest| manifest.style.family_styles.remove(alias)) else {
        return Vec::new();
    };
    let public = laravel::config().app.public_path("");

    let mut files: Vec<(bool, std::path::PathBuf)> = Vec::new();
    for rule in css.split("@font-face").skip(1) {
        let latin = rule.contains("U+0000");
        for (start, _) in rule.match_indices("url(") {
            let url = rule[start + 4..]
                .split(')')
                .next()
                .unwrap_or_default()
                .trim_matches(['"', '\'', ' ']);
            let Some(path) = url.strip_prefix("/build/") else {
                continue;
            };
            let file = public.join("build").join(path);
            if !files.iter().any(|(_, known)| *known == file) {
                files.push((latin, file));
            }
        }
    }
    files.sort_by_key(|(latin, _)| !latin);
    files.into_iter().map(|(_, file)| file).collect()
}

/// Whether `choice` is the system font or a configured font.
pub fn is_choice(choice: &str) -> bool {
    choice == SYSTEM || available().iter().any(|font| font.alias == choice)
}

/// The `<head>` tags for a page whose body and headings use `body` and `heading` (font aliases, or
/// `system`). `None` when no fonts are built.
pub fn head(body: &str, heading: &str) -> Option<FontsHead> {
    let manifest = manifest()?;
    let in_use: Vec<&str> = [body, heading]
        .into_iter()
        .filter(|alias| is_alias(alias) && manifest.families.contains_key(*alias))
        .collect();

    let asset_base = laravel::config().section::<Cms>().asset_base();
    let url = |file: &str| format!("{asset_base}/build/{file}");

    let mut preloads: Vec<FontPreload> = manifest
        .preloads
        .iter()
        .filter(|preload| in_use.contains(&preload.alias.as_str()))
        .filter_map(|preload| {
            let url = match (&preload.url, &preload.file) {
                (Some(url), _) => url.clone(),
                (None, Some(file)) => url(file),
                (None, None) => return None,
            };
            Some(FontPreload {
                url,
                mime: preload.mime.clone(),
            })
        })
        .collect();
    preloads.dedup_by(|a, b| a.url == b.url);

    let mut variables = String::new();
    for (variable, alias) in [("--font-body", body), ("--font-heading", heading)] {
        if in_use.contains(&alias) {
            variables.push_str(&format!("{variable}: var(--font-{alias}); "));
        }
    }

    // The font CSS is a few kilobytes: inlining it spares every page a render-blocking request,
    // which slow phones feel the most. Its font URLs are root-relative, so they follow ASSET_URL.
    let inline_css = manifest.style.inline.clone().or_else(|| {
        let css = manifest.built_css.as_deref()?;
        Some(["url(\"", "url('", "url("].iter().fold(css.to_owned(), |css, open| {
            css.replace(&format!("{open}/build/"), &format!("{open}{asset_base}/build/"))
        }))
    });
    let stylesheet = match inline_css {
        Some(_) => None,
        None => manifest.style.file.as_deref().map(url),
    };

    Some(FontsHead {
        stylesheet,
        inline_css,
        preloads,
        variables,
    })
}

/// Shares the font tags the root views put in `<head>`, for the fonts chosen in Settings.
#[middleware]
pub async fn share_fonts(request: Request, next: Next) -> laravel::Result<Response> {
    if laravel::config().section::<FontsEnabled>().enabled {
        let chosen = settings::of("fonts".to_owned()).await?;
        if let Some(head) = head(chosen.text("body"), chosen.text("heading")) {
            view::share("fonts", head);
        }
    }

    Ok(next.run(request).await)
}

/// Aliases end up inside a `<style>` tag, so only plain slugs are accepted.
fn is_alias(alias: &str) -> bool {
    !alias.is_empty()
        && alias
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn manifest() -> Option<Manifest> {
    let config = laravel::config();

    if let Some(path) = &config.section::<FontsConfig>().manifest {
        return read(std::path::Path::new(path));
    }

    // While Vite's dev server runs, its manifest changes with each restart: read it every time.
    if config.app.public_path("hot").exists() {
        return read(&config.app.public_path("fonts-manifest.dev.json"));
    }

    static BUILT: OnceLock<Option<Manifest>> = OnceLock::new();
    BUILT
        .get_or_init(|| read(&config.app.public_path("build/fonts-manifest.json")))
        .clone()
}

fn read(path: &std::path::Path) -> Option<Manifest> {
    let json = std::fs::read_to_string(path).ok()?;

    match serde_json::from_str::<Manifest>(&json) {
        Ok(mut manifest) => {
            // `style.file` is relative to the manifest's folder (`public/build`).
            manifest.built_css = manifest
                .style
                .file
                .as_deref()
                .zip(path.parent())
                .and_then(|(file, dir)| std::fs::read_to_string(dir.join(file)).ok());
            Some(manifest)
        }
        Err(error) => {
            tracing::warn!("ignoring the font manifest at {}: {error}", path.display());
            None
        }
    }
}
