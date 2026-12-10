//! The UI kit the public site is built with: `cms.ui.json`, set by `npm run ui:set <kit>`. It's
//! compiled in, like the frontend build it describes.

use std::sync::LazyLock;

static KIT: LazyLock<String> = LazyLock::new(|| {
    serde_json::from_str::<serde_json::Value>(include_str!("../../cms.ui.json"))
        .ok()
        .and_then(|json| json["site"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "shadcn".to_owned())
});

/// The site's UI kit: shadcn, reka, nuxtui, primevue, vuetify, tailwind or none.
pub fn site() -> &'static str {
    &KIT
}

/// Whether the site's kit adds `<style>` tags or `style` attributes (Nuxt UI's colours, PrimeVue's
/// theme, Vuetify's sizes in server-rendered markup), which a nonce-only style policy would block.
pub fn needs_inline_styles() -> bool {
    matches!(site(), "nuxtui" | "primevue" | "vuetify")
}
