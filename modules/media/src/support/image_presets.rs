//! Named image presets (`thumbnail`, `hero`, …), like @nuxt/image's: defined once in
//! `resources/js/shared/image-presets.json`, which both Vue bundles import for `<Image preset>`
//! (its `sizes` and classes) and the server reads here for the widest copy a `srcset` offers.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Preset {
    /// The widest copy offered, in pixels.
    pub width: u32,
    /// The `sizes` attribute: how wide the image is shown.
    pub sizes: String,
    /// Tailwind classes for its shape, such as `aspect-video w-full object-cover`.
    pub class: String,
}

static PRESETS: LazyLock<BTreeMap<String, Preset>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../resources/js/shared/image-presets.json"))
        .expect("image-presets.json maps names to presets")
});

pub fn get(name: &str) -> Option<&'static Preset> {
    PRESETS.get(name)
}

pub fn names() -> impl Iterator<Item = &'static str> {
    PRESETS.keys().map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::images::WIDTHS;

    #[test]
    fn image_6_presets_parse_and_ask_for_widths_the_server_makes() {
        for name in ["thumbnail", "content", "hero", "og"] {
            let preset = get(name).unwrap_or_else(|| panic!("{name} preset"));
            assert!(WIDTHS.contains(&preset.width), "{name}: {}", preset.width);
            assert!(!preset.sizes.is_empty());
        }
        assert!(get("billboard").is_none());
        assert_eq!(names().count(), 4);
    }
}
