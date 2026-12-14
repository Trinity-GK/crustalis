//! Refuses passwords known from data breaches, using Have I Been Pwned's range API with
//! k-anonymity: only the first five characters of the password's SHA-1 hash leave the server, and
//! the reply (padded, so its size says nothing either) is searched here. If the service can't be
//! reached within a few seconds the password is accepted, so an outage never blocks sign-ups.
//! `PASSWORD_BREACH_CHECK=false` turns it off (tests and offline installs).

use laravel::http::client;
use laravel::prelude::*;
use laravel::validation::{Field, RuleError, ValidationRule};
use sha1::{Digest, Sha1};

use cms_kernel::config::cms::Cms;

const RANGE_API: &str = "https://api.pwnedpasswords.com/range/";

/// The validation rule: `#[validate(required, password, NotBreached)]`.
pub struct NotBreached;

impl ValidationRule for NotBreached {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(password) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        if !laravel::config().section::<Cms>().password_breach_check {
            return Ok(());
        }

        match times_seen(password).await {
            Some(count) if count > 0 => Err(field.reject(
                "This password has appeared in a data breach, so attackers try it first. Choose a different one.",
            )),
            _ => Ok(()),
        }
    }
}

/// How often the password appears in known breaches, or `None` when the service couldn't answer.
pub async fn times_seen(password: &str) -> Option<u64> {
    let hash = hex_upper(&Sha1::digest(password.as_bytes()));
    let (prefix, suffix) = hash.split_at(5);

    let response = client::get(format!("{RANGE_API}{prefix}"))
        .header("add-padding", "true")
        .timeout(3.seconds())
        .await
        .ok()
        .filter(|response| response.successful())?;

    Some(count_in(&response.text(), suffix))
}

/// The count for `suffix` in a range reply: lines of `SUFFIX:COUNT`. Padding lines count 0.
fn count_in(body: &str, suffix: &str) -> u64 {
    body.lines()
        .filter_map(|line| line.trim().split_once(':'))
        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(suffix))
        .and_then(|(_, count)| count.trim().parse().ok())
        .unwrap_or(0)
}

fn hex_upper(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_suffix_in_a_range_reply() {
        let body = "0018A45C4D1DEF81644B54AB7F969B88D65:1\r\n1E4C9B93F3F0682250B6CF8331B7EE68FD8:3861493\r\nFFFFF00000000000000000000000000000:0";

        assert_eq!(count_in(body, "1E4C9B93F3F0682250B6CF8331B7EE68FD8"), 3_861_493);
        assert_eq!(count_in(body, "1e4c9b93f3f0682250b6cf8331b7ee68fd8"), 3_861_493);
        assert_eq!(count_in(body, "AAAAA"), 0);
    }

    #[test]
    fn only_the_first_five_characters_are_sent() {
        // SHA-1("password") = 5BAA61E4C9B93F3F0682250B6CF8331B7EE68FD8
        let hash = hex_upper(&Sha1::digest(b"password"));
        assert_eq!(hash.split_at(5), ("5BAA6", "1E4C9B93F3F0682250B6CF8331B7EE68FD8"));
    }
}
