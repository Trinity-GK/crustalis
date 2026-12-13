//! Phone fields: stored as E.164 (`+31201234567`), read as the site's country's when they have no
//! country code, and shown in that country's own format, or the international one for others.

use phonenumber::Mode;
use serde_json::{Value, json};

use crate::support::local::Local;

/// `text` as E.164, when it's a real phone number.
pub fn accept(text: &str, local: &Local) -> Option<String> {
    if text.chars().count() > 40 || text.chars().any(char::is_control) {
        return None;
    }
    let number = phonenumber::parse(local.country, text).ok()?;
    phonenumber::is_valid(&number).then(|| number.format().mode(Mode::E164).to_string())
}

/// `{number, text}`: the E.164 number for a `tel:` link and the number as people write it.
pub fn shown(stored: &str, local: &Local) -> Option<Value> {
    let number = phonenumber::parse(None, stored).ok()?;
    let mode = match local.country.is_some() && number.country().id() == local.country {
        true => Mode::National,
        false => Mode::International,
    };
    Some(json!({ "number": stored, "text": number.format().mode(mode).to_string() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_for_the_sites_country_and_shown_its_way() {
        let dutch = Local::new("NL", "Europe/Amsterdam");
        assert_eq!(accept("020 123 4567", &dutch).as_deref(), Some("+31201234567"));
        assert_eq!(accept("+44 20 7946 0958", &dutch).as_deref(), Some("+442079460958"));
        assert_eq!(accept("12", &dutch), None);
        assert_eq!(accept("call us", &dutch), None);
        // Without a country, only international numbers are understood.
        assert_eq!(accept("020 123 4567", &Local::new("", "UTC")), None);

        assert_eq!(shown("+31201234567", &dutch).unwrap()["text"], "020 123 4567");
        assert_eq!(shown("+442079460958", &dutch).unwrap()["text"], "+44 20 7946 0958");
    }
}
