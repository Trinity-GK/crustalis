//! Address fields: street, city, region, postal code and country, shown in the country's own order.
//! With the maps module an address can also have coordinates (`lat`, `lng`), so it's on the map.

use serde_json::{Map, Value, json};

use crate::support::content_types::{NotAPlace, location};
use crate::support::local::{self, Local};

/// The parts of an address, with the most characters each may have.
const PARTS: &[(&str, usize)] = &[("street", 300), ("city", 100), ("region", 100), ("postal_code", 20)];

/// An address as stored, its empty parts left out; nothing when every part is empty.
pub fn accept(value: &Value) -> Result<Option<Value>, NotAPlace> {
    let Value::Object(address) = value else {
        return match value.is_null() || value.as_str() == Some("") {
            true => Ok(None),
            false => Err(NotAPlace),
        };
    };
    let mut stored = Map::new();
    for (key, max) in PARTS {
        let text = match address.get(*key) {
            None | Some(Value::Null) => continue,
            Some(Value::String(text)) => text.replace("\r\n", "\n"),
            Some(_) => return Err(NotAPlace),
        };
        let text = text.trim();
        // Only the street can have more than one line, and at most three.
        let lines = text.lines().count();
        let bad = text.chars().any(|c| c.is_control() && c != '\n') || (*key != "street" && lines > 1) || lines > 3;
        if text.chars().count() > *max || bad {
            return Err(NotAPlace);
        }
        if !text.is_empty() {
            stored.insert((*key).to_owned(), Value::from(text));
        }
    }
    match address.get("country").and_then(Value::as_str).map(str::trim) {
        None | Some("") => {}
        Some(code) => {
            let country = local::country(code).ok_or(NotAPlace)?;
            stored.insert("country".to_owned(), Value::from(country.as_ref()));
        }
    }
    if stored.is_empty() {
        return Ok(None);
    }
    let coordinates = json!({ "lat": address.get("lat"), "lng": address.get("lng") });
    if let Some(place) = location(&coordinates)? {
        stored.insert("lat".to_owned(), place["lat"].clone());
        stored.insert("lng".to_owned(), place["lng"].clone());
    }
    Ok(Some(Value::Object(stored)))
}

/// `{lines, country, lat, lng}`: the address's lines in its country's order, and its country's two
/// letters when it isn't the site's (the site names it in the reader's language).
pub fn shown(stored: &Value, local: &Local) -> Option<Value> {
    let part = |key: &str| stored[key].as_str().filter(|text| !text.is_empty());
    let country = part("country");
    let lines = lines(
        country.or(local.country_code()).unwrap_or_default(),
        part("street")
            .map(|street| street.lines().collect())
            .unwrap_or_default(),
        part("city"),
        part("region"),
        part("postal_code"),
    );
    let foreign = country.filter(|code| Some(*code) != local.country_code());
    Some(json!({
        "lines": lines,
        "country": foreign,
        "lat": stored.get("lat"),
        "lng": stored.get("lng"),
    }))
}

/// The address's lines, without the country, in the order its country writes them.
fn lines(
    country: &str,
    street: Vec<&str>,
    city: Option<&str>,
    region: Option<&str>,
    postal: Option<&str>,
) -> Vec<String> {
    let join = |parts: &[Option<&str>], with: &str| {
        let parts: Vec<&str> = parts.iter().flatten().copied().collect();
        (!parts.is_empty()).then(|| parts.join(with))
    };
    let street: Vec<Option<String>> = street.into_iter().map(|line| Some(line.to_owned())).collect();
    let rest: Vec<Option<String>> = match country {
        // Largest to smallest, as one line, after the postal code.
        "JP" => vec![postal.map(|code| format!("〒{code}")), join(&[region, city], "")],
        "CN" | "TW" => vec![postal.map(str::to_owned), join(&[region, city], "")],
        "KR" => vec![join(&[region, city], " "), postal.map(str::to_owned)],
        "US" | "CA" | "AU" => {
            let place = join(&[region, postal], " ");
            vec![join(&[city, place.as_deref()], ", ")]
        }
        "GB" | "IE" => vec![
            city.map(str::to_owned),
            region.map(str::to_owned),
            postal.map(str::to_owned),
        ],
        _ => vec![join(&[postal, city], " "), region.map(str::to_owned)],
    };
    let lines = match country {
        "JP" | "CN" | "TW" | "KR" => {
            let mut lines = rest;
            lines.extend(street);
            lines
        }
        _ => {
            let mut lines = street;
            lines.extend(rest);
            lines
        }
    };
    lines.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_checked_and_kept_without_empty_parts() {
        assert_eq!(
            accept(
                &json!({ "street": " Damrak 1 ", "city": "Amsterdam", "region": "", "country": "nl", "lat": "", "lng": null })
            ),
            Ok(Some(
                json!({ "street": "Damrak 1", "city": "Amsterdam", "country": "NL" })
            ))
        );
        assert_eq!(
            accept(&json!({ "city": "Tokyo", "lat": 35.68, "lng": "139.76" })),
            Ok(Some(json!({ "city": "Tokyo", "lat": 35.68, "lng": 139.76 })))
        );
        assert_eq!(accept(&json!({ "street": "", "country": "" })), Ok(None));
        assert_eq!(accept(&json!({ "city": "Paris", "country": "France" })), Err(NotAPlace));
        assert_eq!(accept(&json!({ "city": "Two\nlines" })), Err(NotAPlace));
        assert_eq!(accept(&json!({ "city": "Rome", "lat": 95, "lng": 1 })), Err(NotAPlace));
    }

    #[test]
    fn each_country_writes_addresses_its_own_way() {
        let address = |country: &str| json!({ "street": "1 Main Street\nUnit 2", "city": "Springfield", "region": "IL", "postal_code": "62701", "country": country });
        let dutch = Local::new("NL", "UTC");
        let shown = |country: &str| shown(&address(country), &dutch).unwrap();

        assert_eq!(
            shown("US")["lines"],
            json!(["1 Main Street", "Unit 2", "Springfield, IL 62701"])
        );
        assert_eq!(shown("US")["country"], "US");
        assert_eq!(
            shown("NL")["lines"],
            json!(["1 Main Street", "Unit 2", "62701 Springfield", "IL"])
        );
        assert_eq!(
            shown("NL")["country"],
            Value::Null,
            "the site's own country isn't named"
        );
        assert_eq!(
            shown("GB")["lines"],
            json!(["1 Main Street", "Unit 2", "Springfield", "IL", "62701"])
        );

        let tokyo = json!({ "street": "丸の内1-9-1", "city": "千代田区", "region": "東京都", "postal_code": "100-0005", "country": "JP" });
        assert_eq!(
            super::shown(&tokyo, &dutch).unwrap()["lines"],
            json!(["〒100-0005", "東京都千代田区", "丸の内1-9-1"])
        );
    }
}
