//! The site's email style (Admin → Settings → Email): what every template can use as
//! `{{ style.* }}`, so changing a colour or the logo restyles every email without editing MJML.

use std::collections::BTreeMap;

use cms_kernel::modules::settings::{self, ModuleSettings};
use cms_kernel::support::sites;

/// The values as `style.<key>`, checked: a colour that isn't a hex colour, or a logo address that
/// isn't `https://` or a path on the site, falls back to the default.
/// `style.site` is the name the site shows visitors (Admin → Settings → General), not the label
/// staff gave it under Admin → Sites.
pub async fn current() -> laravel::Result<BTreeMap<&'static str, String>> {
    let settings = settings::of("email".to_owned()).await?;
    let site_name = cms_kernel::support::settings::current().await?.site_name.clone();
    let site_url = sites::url_of(sites::current_id()).await?;
    Ok(from_settings(&settings, site_name, &site_url))
}

pub fn from_settings(settings: &ModuleSettings, site_name: String, site_url: &str) -> BTreeMap<&'static str, String> {
    let colour = |key: &str, fallback: &str| {
        let value = settings.text(key).trim();
        match is_colour(value) {
            true => value.to_owned(),
            false => fallback.to_owned(),
        }
    };
    let logo = settings.text("logo").trim();
    let logo = match logo {
        _ if logo.starts_with("https://") => logo.to_owned(),
        _ if logo.starts_with('/') && !logo.starts_with("//") => format!("{}{logo}", site_url.trim_end_matches('/')),
        _ => String::new(),
    };

    BTreeMap::from([
        ("site", site_name),
        ("site_url", site_url.to_owned()),
        ("logo", logo),
        ("background", colour("background", "#f4f4f5")),
        ("body", colour("body", "#ffffff")),
        ("text", colour("text", "#18181b")),
        ("link", colour("link", "#2563eb")),
        ("button", colour("button", "#18181b")),
        ("button_text", colour("button_text", "#ffffff")),
        ("font", font(settings.text("font")).to_owned()),
        (
            "radius",
            match settings.text("button_shape") {
                "square" => "0px",
                "pill" => "999px",
                _ => "6px",
            }
            .to_owned(),
        ),
        ("width", format!("{}px", settings.number("width").clamp(480, 760))),
        ("footer", settings.text("footer").trim().to_owned()),
        ("address", settings.text("postal_address").trim().to_owned()),
    ])
}

/// The font choices, as stacks every mail app has.
pub const FONTS: &[(&str, &str)] = &[
    ("sans", "Sans-serif (Helvetica, Arial)"),
    ("serif", "Serif (Georgia, Times)"),
    ("system", "The reader's system font"),
    ("mono", "Monospace"),
];

fn font(choice: &str) -> &'static str {
    match choice {
        "serif" => "Georgia, 'Times New Roman', serif",
        "system" => "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif",
        "mono" => "Menlo, Consolas, monospace",
        _ => "Helvetica, Arial, sans-serif",
    }
}

fn is_colour(value: &str) -> bool {
    value
        .strip_prefix('#')
        .is_some_and(|hex| matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::is_colour;

    #[test]
    fn email_style_colours_are_hex_only() {
        assert!(is_colour("#fff"));
        assert!(is_colour("#12aBcd"));
        assert!(!is_colour("red"));
        assert!(!is_colour("#12345\" onload=\"x"));
    }
}
