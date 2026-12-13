//! The `map` block. Its places are listed as text, so the map is never the only way to see them;
//! the site's script (resources/js/site/FooterItem.vue) draws the map beside the list and, for
//! `type:`, fetches the items: they change without the page being rebuilt.
//!
//! ````markdown
//! ```map
//! place: Our shop | 52.3731, 4.8926 | Damrak 1, Amsterdam
//! type: shop
//! zoom: 14
//! ```
//! ````

use serde_json::json;

use cms_kernel::modules::escape;
use cms_kernel::support::i18n;
use cms_module_pages::hooks::{Block, BlockType};

pub const BLOCKS: &[Block] = &[Block {
    kind: "map",
    render,
    classes: &[("div", &["maps-map"]), ("ul", &["maps-list"]), ("p", &["maps-empty"])],
}];

/// A place written in the block: `name | lat, lng | address`.
#[derive(Debug, PartialEq)]
struct Written {
    name: String,
    lat: f64,
    lng: f64,
    address: Option<String>,
}

fn written(line: &str) -> Option<Written> {
    let mut parts = line.split('|').map(str::trim);
    let name = parts.next().filter(|name| !name.is_empty())?.to_owned();
    let (lat, lng) = parts.next()?.split_once(',')?;
    let (lat, lng) = (lat.trim().parse::<f64>().ok()?, lng.trim().parse::<f64>().ok()?);
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lng) {
        return None;
    }
    let address = parts.next().filter(|address| !address.is_empty()).map(str::to_owned);
    Some(Written {
        name,
        lat,
        lng,
        address,
    })
}

fn render(source: &str) -> String {
    let mut places = Vec::new();
    let (mut kind, mut zoom) = (String::new(), None);
    for line in source.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match key.trim().to_ascii_lowercase().as_str() {
            "place" if places.len() < 100 => places.extend(written(value)),
            "type" => {
                kind = value
                    .trim()
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .take(40)
                    .collect();
            }
            "zoom" => zoom = value.trim().parse::<u8>().ok().map(|zoom| zoom.clamp(1, 19)),
            _ => {}
        }
    }

    let markers: Vec<_> = places
        .iter()
        .map(|place| json!({ "name": place.name, "lat": place.lat, "lng": place.lng, "address": place.address }))
        .collect();
    let list: String = places
        .iter()
        .map(|place| match &place.address {
            Some(address) => format!(
                "<li><strong>{}</strong><br>{}</li>",
                escape(&place.name),
                escape(address)
            ),
            None => format!("<li><strong>{}</strong></li>", escape(&place.name)),
        })
        .collect();
    let list = match (list.is_empty(), kind.is_empty()) {
        (false, _) => format!(r#"<ul class="maps-list">{list}</ul>"#),
        // The script lists the type's items here.
        (true, false) => r#"<ul class="maps-list"></ul>"#.to_owned(),
        (true, true) => format!(
            r#"<p class="maps-empty">{}</p>"#,
            escape(&i18n::trans("No places on this map yet."))
        ),
    };
    format!(
        r#"<div class="maps-map" data-maps-places="{}" data-maps-type="{kind}" data-maps-zoom="{}">{list}</div>"#,
        escape(&serde_json::Value::from(markers).to_string()),
        zoom.map(|zoom| zoom.to_string()).unwrap_or_default(),
    )
}

pub fn block_types() -> Vec<BlockType> {
    vec![
        BlockType::new("map", "Map")
            .icon("i-lucide-map")
            .example("place: Our shop | 52.3731, 4.8926 | Damrak 1, Amsterdam\nzoom: 14"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_needs_a_name_and_coordinates_in_range() {
        assert_eq!(
            written(" Our shop | 52.3731, 4.8926 | Damrak 1 "),
            Some(Written {
                name: "Our shop".into(),
                lat: 52.3731,
                lng: 4.8926,
                address: Some("Damrak 1".into())
            })
        );
        assert_eq!(written("Somewhere | 95, 4"), None);
        assert_eq!(written(" | 52, 4"), None);
        assert_eq!(written("Shop | north"), None);
    }

    #[test]
    fn the_block_lists_its_places_as_text_and_escapes_them() {
        let html = render("place: <b>Shop</b> | 52.37, 4.89 | Damrak \"1\"\ntype: shop<script>\nzoom: 40");
        assert!(
            html.contains("<li><strong>&lt;b&gt;Shop&lt;/b&gt;</strong><br>Damrak &quot;1&quot;</li>"),
            "{html}"
        );
        assert!(html.contains(r#"data-maps-type="shopscript""#), "{html}");
        assert!(html.contains(r#"data-maps-zoom="19""#), "{html}");
        assert!(html.contains("&quot;lat&quot;:52.37"), "{html}");
        assert!(!html.contains("<b>"), "{html}");
    }
}
