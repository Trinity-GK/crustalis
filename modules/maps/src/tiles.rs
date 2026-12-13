//! Where the map's tiles come from, as staff set it under Admin → Settings → Maps, and what the
//! content security policy has to allow for it.

use serde::Serialize;

use cms_kernel::modules::settings::ModuleSettings;

/// No key and no cookies: the default.
pub const OPENFREEMAP: &str = "https://tiles.openfreemap.org/styles/liberty";

/// What the browser needs to draw maps (`modules.maps` on both bundles).
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tiles {
    /// `openfreemap`, `self_hosted` or `custom`.
    pub source: &'static str,
    /// A MapLibre style's address, for `openfreemap` and `custom`.
    pub style: Option<String>,
    /// The `.pmtiles` file's address, for `self_hosted`.
    pub file: Option<String>,
    /// Where the fonts for place names are (`…/{fontstack}/{range}.pbf`), for `self_hosted`;
    /// without them the map has no labels.
    pub glyphs: Option<String>,
    /// The tile host may set cookies, so a map loads only when the visitor asks for it.
    pub ask_first: bool,
    /// Who made the map data, shown on the map.
    pub attribution: String,
}

impl Tiles {
    pub fn of(settings: &ModuleSettings) -> Self {
        let text = |key: &str| Some(settings.text(key).trim().to_owned()).filter(|text| !text.is_empty());
        let address = |key: &str| text(key).filter(|value| is_address(value));
        let attribution = text("attribution").unwrap_or_else(|| "© OpenStreetMap contributors".to_owned());
        match settings.text("tiles") {
            "self_hosted" => Self {
                source: "self_hosted",
                style: None,
                file: address("file"),
                glyphs: address("glyphs"),
                ask_first: false,
                attribution,
            },
            "custom" => Self {
                source: "custom",
                style: address("style").map(|style| style.replace("{key}", settings.text("key").trim())),
                file: None,
                glyphs: None,
                ask_first: settings.toggle("ask_first"),
                attribution,
            },
            _ => Self {
                source: "openfreemap",
                style: Some(OPENFREEMAP.to_owned()),
                file: None,
                glyphs: None,
                ask_first: false,
                attribution,
            },
        }
    }

    /// The outside origins the browser fetches from: none for files on this site.
    pub fn origins(&self, extra: &str) -> Vec<String> {
        let mut origins: Vec<String> = [&self.style, &self.file, &self.glyphs]
            .into_iter()
            .flatten()
            .filter_map(|address| origin(address))
            .collect();
        if self.source == "custom" {
            origins.extend(extra.split([',', '\n', ' ']).filter_map(origin));
        }
        origins.sort();
        origins.dedup();
        origins
    }
}

/// `https://…` or a path on this site.
fn is_address(text: &str) -> bool {
    (text.starts_with("https://") || (text.starts_with('/') && !text.starts_with("//")))
        && !text
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '\'')
}

/// `https://host[:port]` of an `https://` address.
fn origin(address: &str) -> Option<String> {
    let url = url::Url::parse(address.trim()).ok()?;
    (url.scheme() == "https").then(|| url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiles(values: &[(&'static str, &str)]) -> Tiles {
        Tiles::of(&ModuleSettings::new(
            crate::SETTINGS,
            values.iter().map(|(key, value)| (*key, (*value).to_owned())),
        ))
    }

    #[test]
    fn openfreemap_by_default_and_nothing_outside_for_a_file_here() {
        let default = tiles(&[]);
        assert_eq!(default.style.as_deref(), Some(OPENFREEMAP));
        assert_eq!(default.origins(""), ["https://tiles.openfreemap.org"]);

        let here = tiles(&[("tiles", "self_hosted"), ("file", "/storage/maps/city.pmtiles")]);
        assert_eq!(here.file.as_deref(), Some("/storage/maps/city.pmtiles"));
        assert!(here.origins("").is_empty());
    }

    #[test]
    fn a_custom_style_gets_its_key_and_only_https_hosts() {
        let custom = tiles(&[
            ("tiles", "custom"),
            ("style", "https://api.maptiler.com/maps/streets/style.json?key={key}"),
            ("key", "abc"),
            ("hosts", "https://cdn.example.com, http://insecure.example.com"),
            ("ask_first", "1"),
        ]);
        assert_eq!(
            custom.style.as_deref(),
            Some("https://api.maptiler.com/maps/streets/style.json?key=abc")
        );
        assert!(custom.ask_first);
        assert_eq!(
            custom.origins("https://cdn.example.com, http://insecure.example.com"),
            ["https://api.maptiler.com", "https://cdn.example.com"]
        );
        assert_eq!(
            tiles(&[("tiles", "custom"), ("style", "javascript:alert(1)")]).style,
            None
        );
    }
}
