//! Time-based one-time passwords (RFC 6238): SHA-1, 6 digits, 30-second steps, one step of drift.

use constant_time_eq::constant_time_eq;
use totp_rs::{Algorithm, Builder, Secret, Totp};

pub const RECOVERY_CODE_COUNT: usize = 8;

/// A new random 160-bit secret, base32-encoded as authenticator apps expect.
pub fn generate_secret() -> String {
    Secret::generate().to_base32()
}

/// The `otpauth://` QR code as a `data:` URI, so the page needs no external image host.
pub fn qr_code_data_uri(secret: &str, account: &str) -> laravel::Result<String> {
    let png = totp(secret, account)?
        .to_qr_base64()
        .map_err(|error| laravel::Error::msg(format!("couldn't draw the 2FA QR code: {error}")))?;

    Ok(format!("data:image/png;base64,{png}"))
}

/// The time step the code belongs to, if it's valid now and newer than `last_step` (codes are single-use).
pub fn verify(secret: &str, code: &str, last_step: Option<i64>) -> laravel::Result<Option<i64>> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();

    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Ok(None);
    }

    let now = u64::try_from(laravel::now().timestamp().as_second()).unwrap_or_default();

    let step = totp(secret, "")?
        .check(&code, now)
        .and_then(|step| i64::try_from(step).ok())
        .filter(|step| last_step.is_none_or(|last| *step > last));

    Ok(step)
}

/// The code for a moment in time, for tests and local tooling.
pub fn code_at(secret: &str, unix_seconds: u64) -> laravel::Result<String> {
    Ok(totp(secret, "")?.generate(unix_seconds).to_string())
}

pub fn generate_recovery_codes() -> Vec<String> {
    (0..RECOVERY_CODE_COUNT)
        .map(|_| {
            let raw = laravel::str::random(10).to_lowercase();
            format!("{}-{}", &raw[..5], &raw[5..])
        })
        .collect()
}

/// The remaining codes after spending `input`, or `None` when it matches none of them.
pub fn spend_recovery_code(codes: &[String], input: &str) -> Option<Vec<String>> {
    let input = input.trim().to_lowercase();

    let position = codes
        .iter()
        .position(|code| constant_time_eq(code.as_bytes(), input.as_bytes()))?;

    let mut remaining = codes.to_vec();
    remaining.remove(position);

    Some(remaining)
}

fn totp(secret: &str, account: &str) -> laravel::Result<Totp> {
    let secret = Secret::try_from_base32(secret)
        .map_err(|error| laravel::Error::msg(format!("the stored 2FA secret is invalid: {error}")))?;

    Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_step_duration(30)
        .with_secret(secret)
        .with_issuer(Some(laravel::config().app.name.replace(':', "")))
        .with_account_name(account.replace(':', ""))
        .build()
        .map_err(|error| laravel::Error::msg(format!("couldn't build the 2FA generator: {error}")))
}
