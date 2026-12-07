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
