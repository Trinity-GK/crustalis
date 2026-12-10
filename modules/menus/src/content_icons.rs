//! Icons editors may pick for menu links. Icons are bundled at build time, so a name typed into
//! content would render nothing unless the build knew it: the module's content_icons.json is that
//! list, read by both the icon build (vite.config.ts bundles every installed module's) and this check,
//! and shown by the admin's icon picker.

use std::sync::LazyLock;

static ICONS: LazyLock<Vec<String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../content_icons.json")).expect("content_icons.json is a list")
});

pub fn all() -> &'static [String] {
    &ICONS
}

pub fn is_allowed(name: &str) -> bool {
    ICONS.iter().any(|icon| icon == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_1_the_list_is_set_prefixed_names() {
        assert!(!all().is_empty());
        assert!(all().iter().all(|name| {
            name.split_once(':').is_some_and(|(set, icon)| {
                !set.is_empty()
                    && !icon.is_empty()
                    && icon
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            })
        }));
        assert!(is_allowed("lucide:house"));
        assert!(!is_allowed("lucide:not-in-the-list"));
    }
}
