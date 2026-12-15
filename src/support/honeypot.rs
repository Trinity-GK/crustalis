//! Bot protection without third parties: a hidden `website` field that people never fill in, plus an
//! encrypted timestamp proving the form was on screen for at least a couple of seconds (and isn't a
//! day-old replay). Bots that post straight to the endpoint fail both.

use laravel::crypt;
use serde::Serialize;
use ts_rs::TS;

pub const FIELD: &str = "website";
pub const MIN_SECONDS: i64 = 2;
pub const MAX_SECONDS: i64 = 24 * 60 * 60;

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Honeypot {
    pub field: &'static str,
    pub token: String,
}

/// The values a form renders: the trap field's name and a fresh encrypted timestamp.
pub fn issue() -> laravel::Result<Honeypot> {
    Ok(Honeypot {
        field: FIELD,
        token: crypt::encrypt_string(&laravel::now().timestamp().as_second().to_string())?,
    })
}

/// Whether a submission looks human: trap empty, and rendered between 2 seconds and a day ago.
pub fn passes(trap: Option<&str>, token: Option<&str>) -> bool {
    if trap.is_some_and(|value| !value.trim().is_empty()) {
        return false;
    }

    let Some(issued) = token
        .and_then(|token| crypt::decrypt_string(token).ok())
        .and_then(|issued| issued.parse::<i64>().ok())
    else {
        return false;
    };

    let age = laravel::now().timestamp().as_second() - issued;

    (MIN_SECONDS..=MAX_SECONDS).contains(&age)
}

/// Emails one address may be sent from a public form (a reset or sign-in link, a confirmation) for
/// one `purpose` in an hour, from every visitor together.
pub const EMAILS_PER_ADDRESS: laravel::rate_limit::Limit = laravel::rate_limit::Limit::per_hour(3);

/// Whether a public form may email `address` for `purpose` again. The forms are limited per visitor
/// too, but someone with many addresses could otherwise fill a stranger's inbox. Past the limit a
/// form answers as usual and sends nothing, so the answer says nothing about the address.
pub async fn may_email(purpose: &str, address: &str) -> laravel::Result<bool> {
    let key = format!("emails:{purpose}:{}", address.trim().to_lowercase());

    Ok(laravel::rate_limit::attempt(&key, EMAILS_PER_ADDRESS).await?.is_ok())
}
