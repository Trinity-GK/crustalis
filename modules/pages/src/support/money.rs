//! Money fields: an amount in the currency's smallest unit (cents) and the currency, such as
//! `{"amount": 1999, "currency": "EUR"}`. The site formats it in the reader's language; nothing is
//! converted.

use serde_json::{Value, json};

/// The currencies a money field takes, with how many decimals each has.
pub const CURRENCIES: &[(&str, u32)] = &[
    ("AED", 2),
    ("ARS", 2),
    ("AUD", 2),
    ("BGN", 2),
    ("BHD", 3),
    ("BRL", 2),
    ("CAD", 2),
    ("CHF", 2),
    ("CLP", 0),
    ("CNY", 2),
    ("COP", 2),
    ("CZK", 2),
    ("DKK", 2),
    ("EGP", 2),
    ("EUR", 2),
    ("GBP", 2),
    ("HKD", 2),
    ("HUF", 2),
    ("IDR", 2),
    ("ILS", 2),
    ("INR", 2),
    ("ISK", 0),
    ("JPY", 0),
    ("KRW", 0),
    ("KWD", 3),
    ("MXN", 2),
    ("MYR", 2),
    ("NGN", 2),
    ("NOK", 2),
    ("NZD", 2),
    ("PHP", 2),
    ("PLN", 2),
    ("RON", 2),
    ("SAR", 2),
    ("SEK", 2),
    ("SGD", 2),
    ("THB", 2),
    ("TRY", 2),
    ("TWD", 2),
    ("UAH", 2),
    ("USD", 2),
    ("VND", 0),
    ("ZAR", 2),
];

/// The most an amount can be, in either direction, in the smallest unit.
const LIMIT: i64 = 1_000_000_000_000_000;

/// What's wrong with a money value.
#[derive(Debug, PartialEq, Eq)]
pub enum NotMoney {
    Currency,
    Amount,
}

/// An amount and a currency, as stored. `amount` is either a whole number in the smallest unit
/// (as stored, so a value read back can be saved again) or text in the main unit, such as
/// `"19.99"` or `"19,99"`. Nothing when both are empty.
pub fn accept(value: &Value) -> Result<Option<Value>, NotMoney> {
    let Value::Object(money) = value else {
        return match value.is_null() || value.as_str() == Some("") {
            true => Ok(None),
            false => Err(NotMoney::Amount),
        };
    };
    let currency = money
        .get("currency")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    let amount = money.get("amount").unwrap_or(&Value::Null);
    let empty = amount.is_null() || amount.as_str().is_some_and(|text| text.trim().is_empty());
    if empty {
        return Ok(None);
    }
    let digits = digits(&currency).ok_or(NotMoney::Currency)?;
    let minor = match amount {
        Value::Number(number) => number.as_i64().ok_or(NotMoney::Amount)?,
        Value::String(text) => minor_units(text, digits).ok_or(NotMoney::Amount)?,
        _ => return Err(NotMoney::Amount),
    };
    match minor.abs() < LIMIT {
        true => Ok(Some(json!({ "amount": minor, "currency": currency }))),
        false => Err(NotMoney::Amount),
    }
}

/// How many decimals `currency` has, when it's one a field takes.
pub fn digits(currency: &str) -> Option<u32> {
    CURRENCIES
        .iter()
        .find(|(code, _)| *code == currency)
        .map(|(_, digits)| *digits)
}

/// `"19.99"` as `1999` for a currency with two decimals.
fn minor_units(text: &str, digits: u32) -> Option<i64> {
    let text: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '_' | '\u{a0}'))
        .collect();
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest.to_owned()),
        None => (false, text),
    };
    let (whole, fraction) = match text.split_once(['.', ',']) {
        Some((whole, fraction)) => (whole, fraction),
        None => (text.as_str(), ""),
    };
    let all_digits = |part: &str| part.chars().all(|c| c.is_ascii_digit());
    if whole.is_empty()
        || !all_digits(whole)
        || !all_digits(fraction)
        || fraction.len() > digits as usize
        || whole.len() > 16
    {
        return None;
    }
    let scale = 10_i64.pow(digits);
    let fraction = format!("{fraction:0<width$}", width = digits as usize);
    let minor = whole.parse::<i64>().ok()? * scale + fraction.parse::<i64>().unwrap_or(0);
    Some(if negative { -minor } else { minor })
}

/// `{amount, currency, digits}`, for the site to format.
pub fn shown(stored: &Value) -> Option<Value> {
    let currency = stored["currency"].as_str()?;
    Some(json!({ "amount": stored["amount"].as_i64()?, "currency": currency, "digits": digits(currency)? }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_are_kept_in_the_smallest_unit() {
        let money = |amount: Value, currency: &str| accept(&json!({ "amount": amount, "currency": currency }));
        assert_eq!(
            money(json!("19.99"), "eur"),
            Ok(Some(json!({ "amount": 1999, "currency": "EUR" })))
        );
        assert_eq!(
            money(json!("19,5"), "EUR"),
            Ok(Some(json!({ "amount": 1950, "currency": "EUR" })))
        );
        assert_eq!(
            money(json!("1 200"), "JPY"),
            Ok(Some(json!({ "amount": 1200, "currency": "JPY" })))
        );
        assert_eq!(
            money(json!("-0.125"), "KWD"),
            Ok(Some(json!({ "amount": -125, "currency": "KWD" })))
        );
        // What's stored saves again unchanged.
        assert_eq!(
            money(json!(1999), "EUR"),
            Ok(Some(json!({ "amount": 1999, "currency": "EUR" })))
        );
        assert_eq!(money(json!(""), "EUR"), Ok(None));

        assert_eq!(money(json!("19.999"), "EUR"), Err(NotMoney::Amount));
        assert_eq!(money(json!("12.5"), "JPY"), Err(NotMoney::Amount));
        assert_eq!(money(json!("1,000.50"), "EUR"), Err(NotMoney::Amount));
        assert_eq!(money(json!(19.99), "EUR"), Err(NotMoney::Amount));
        assert_eq!(money(json!("10"), "XYZ"), Err(NotMoney::Currency));
        assert_eq!(money(json!("99999999999999999"), "EUR"), Err(NotMoney::Amount));
    }
}
