//! Optional error reporting to Sentry or anything that speaks its protocol (GlitchTip, Bugsink,
//! self-hosted Sentry), set by `SENTRY_DSN`. Events go straight to the DSN's envelope endpoint with
//! the framework's HTTP client, so there's no SDK to depend on.
//!
//! What's sent is deliberately thin: the error's type, its message with emails, secrets, tokens and
//! URL credentials scrubbed out, where it happened, the service and the release. Never the request's
//! body, headers, cookies, query string or user. Server failures (5xx) are sampled by
//! `SENTRY_SAMPLE_RATE` and capped per minute; the browsers' share is `SENTRY_FRONTEND_SAMPLE_RATE`
//! (see `resources/js/shared/error-reporting.ts`), and the CSP's `connect-src` only gains the DSN's
//! origin when frontend reporting is on.

use std::sync::Mutex;

use laravel::config::{Config, Section};
use laravel::http::client;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};
use ts_rs::TS;

use crate::config::cms::Cms;

/// The most server events sent in one minute; a failure loop shouldn't burn the plan's quota.
const PER_MINUTE: u32 = 30;

#[derive(Debug, Clone, Section)]
pub struct ErrorReportingConfig {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,

    /// The share of server errors sent, from 0 to 1.
    #[env("SENTRY_SAMPLE_RATE", default = "1.0")]
    pub sample_rate: String,

    /// The share of browser errors sent, from 0 to 1; `0` turns frontend reporting off.
    #[env("SENTRY_FRONTEND_SAMPLE_RATE", default = "0.1")]
    pub frontend_sample_rate: String,

    /// Defaults to `APP_ENV`.
    #[env("SENTRY_ENVIRONMENT")]
    pub environment: Option<String>,
}

impl ErrorReportingConfig {
    pub fn dsn(&self) -> Option<Dsn> {
        self.dsn.as_deref().and_then(Dsn::parse)
    }

    fn rate(value: &str) -> f64 {
        value.trim().parse::<f64>().unwrap_or(0.0).clamp(0.0, 1.0)
    }

    pub fn server_rate(&self) -> f64 {
        Self::rate(&self.sample_rate)
    }

    pub fn browser_rate(&self) -> f64 {
        Self::rate(&self.frontend_sample_rate)
    }
}

/// A Sentry DSN, `https://<public key>@<host>[/<path>]/<project id>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dsn {
    /// `https://host[:port]`, for the CSP.
    pub origin: String,
    /// Where events are posted, with the public key in the query (no custom headers: browsers
    /// then send it without a preflight).
    pub endpoint: String,
}

impl Dsn {
    pub fn parse(dsn: &str) -> Option<Self> {
        let url = url::Url::parse(dsn.trim()).ok()?;
        if !matches!(url.scheme(), "https" | "http") || url.username().is_empty() || url.host_str().is_none() {
            return None;
        }

        let mut segments: Vec<&str> = url.path_segments()?.filter(|segment| !segment.is_empty()).collect();
        let project = segments.pop()?;
        if !project.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        let prefix: String = segments.iter().map(|segment| format!("/{segment}")).collect();
        let origin = url.origin().ascii_serialization();

        Some(Self {
            endpoint: format!(
                "{origin}{prefix}/api/{project}/envelope/?sentry_key={}&sentry_version=7",
                url.username()
            ),
            origin,
        })
    }
}

/// What the browser bundles need to report errors; `null` in the shared props when off.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BrowserReporting {
    pub endpoint: String,
    pub sample_rate: f64,
    pub environment: String,
    pub release: String,
}

fn settings(config: &Config) -> ErrorReportingConfig {
    config.section::<ErrorReportingConfig>().clone()
}

fn environment(config: &Config, settings: &ErrorReportingConfig) -> String {
    settings
        .environment
        .clone()
        .filter(|environment| !environment.trim().is_empty())
        .unwrap_or_else(|| config.app.env.to_string())
}

pub fn release() -> String {
    format!("laravel-rust-cms@{}", env!("CARGO_PKG_VERSION"))
}

pub fn browser(config: &Config) -> Option<BrowserReporting> {
    let settings = settings(config);
    let dsn = settings.dsn()?;
    let sample_rate = settings.browser_rate();

    (sample_rate > 0.0).then(|| BrowserReporting {
        endpoint: dsn.endpoint,
        sample_rate,
        environment: environment(config, &settings),
        release: release(),
    })
}

/// The origin browsers report to, for `connect-src`; `None` unless frontend reporting is on.
pub fn browser_origin(config: &Config) -> Option<String> {
    browser(config)
        .and_then(|_| settings(config).dsn())
        .map(|dsn| dsn.origin)
}

/// Registers the reporter when `SENTRY_DSN` is set (from `with_errors` in `src/app.rs`).
pub fn register(errors: &mut laravel::errors::Errors, config: &Config) {
    let settings = settings(config);
    let Some(dsn) = settings.dsn() else {
        if settings.dsn.as_deref().is_some_and(|dsn| !dsn.trim().is_empty()) {
            tracing::warn!("SENTRY_DSN isn't a valid DSN; errors aren't reported");
        }
        return;
    };

    let rate = settings.server_rate();
    let environment = environment(config, &settings);
    let service = format!("{:?}", config.section::<Cms>().role()).to_lowercase();

    errors.report_all(move |error| {
        if !sampled(rate) || !within_budget() {
            return;
        }

        let body = envelope(&event(error, &environment, &service));
        let endpoint = dsn.endpoint.clone();
        let send = async move {
            // Reporting must never fail anything; a lost report is only logged.
            if let Err(error) = send(&endpoint, body).await {
                tracing::warn!("an error report couldn't be sent: {error}");
            }
        };

        match laravel::context::Context::current() {
            Some(_) => drop(laravel::task::spawn(send)),
            None => drop(tokio::spawn(send)),
        }
    });
}

pub async fn send(endpoint: &str, body: String) -> laravel::Result<()> {
    client::post(endpoint)
        .body(body, "application/x-sentry-envelope")
        .timeout(5.seconds())
        .ensure_successful()
        .await?;

    Ok(())
}

/// A Sentry event for a server failure, with nothing personal in it.
pub fn event(error: &laravel::Error, environment: &str, service: &str) -> Value {
    let message = error.chain().map(ToString::to_string).collect::<Vec<_>>().join(": ");

    json!({
        "event_id": event_id(),
        "timestamp": laravel::now().timestamp().as_second(),
        "platform": "other",
        "level": "error",
        "logger": "laravel",
        "environment": environment,
        "release": release(),
        "tags": { "service": service, "status": error.status().as_u16() },
        "exception": { "values": [{
            "type": error.type_name(),
            "value": scrub(&message),
        }] },
        "extra": { "location": error.location().map(ToString::to_string) },
    })
}

/// The event in Sentry's envelope format: a header line, an item header, then the item.
pub fn envelope(event: &Value) -> String {
    format!(
        "{}\n{}\n{}\n",
        json!({ "event_id": event["event_id"] }),
        json!({ "type": "event" }),
        event
    )
}

/// `text` with emails, credentials in URLs, `key=value` secrets, bearer tokens and long token-like
/// strings replaced. Error messages may quote input, SQL or URLs; none of it should leave.
pub fn scrub(text: &str) -> String {
    const SECRET_KEYS: [&str; 9] = [
        "password",
        "passwd",
        "secret",
        "token",
        "api_key",
        "apikey",
        "authorization",
        "cookie",
        "session",
    ];

    let mut out = String::with_capacity(text.len());
    let mut redact_next = false;

    for (index, word) in text.split(' ').enumerate() {
        if index > 0 {
            out.push(' ');
        }

        let lower = word.to_ascii_lowercase();
        if lower == "bearer" || lower == "basic" {
            out.push_str(word);
            redact_next = true;
            continue;
        }

        if redact_next && !word.is_empty() {
            out.push_str("[redacted]");
            redact_next = false;
            continue;
        }

        // `password=...`, `"token": "..."`: keep the key, drop the value.
        if let Some(position) = word.find(['=', ':'])
            && SECRET_KEYS.iter().any(|key| lower[..position].contains(key))
        {
            out.push_str(&word[..=position]);
            match word[position + 1..].trim_matches(['"', '\'', ',']).is_empty() {
                true => redact_next = true,
                false => out.push_str("[redacted]"),
            }
            continue;
        }

        out.push_str(&scrub_word(word));
    }

    out
}

fn scrub_word(word: &str) -> String {
    let trimmed =
        word.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '(' | ')' | '<' | '>' | ',' | ';' | '[' | ']'));
    let (start, end) = match word.find(trimmed) {
        Some(start) if !trimmed.is_empty() => (start, start + trimmed.len()),
        _ => return word.to_owned(),
    };

    let replacement = if let Some((scheme, rest)) = trimmed.split_once("://")
        && let Some((_, host)) = rest.split_once('@')
    {
        format!("{scheme}://[redacted]@{host}")
    } else if trimmed.contains('@') && trimmed.rsplit('@').next().is_some_and(|domain| domain.contains('.')) {
        "[email]".to_owned()
    } else if looks_like_a_token(trimmed) {
        "[redacted]".to_owned()
    } else {
        return word.to_owned();
    };

    format!("{}{replacement}{}", &word[..start], &word[end..])
}

/// Long runs of letters and digits mixed together, like API keys, session ids and hashes.
fn looks_like_a_token(word: &str) -> bool {
    word.len() >= 24
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '/' | '=' | '.'))
        && word.chars().any(|c| c.is_ascii_digit())
        && word.chars().any(|c| c.is_ascii_alphabetic())
}

fn event_id() -> String {
    let mut bytes = [0u8; 16];
    let _ = getrandom::fill(&mut bytes);
    hex::encode(bytes)
}

fn sampled(rate: f64) -> bool {
    if rate >= 1.0 {
        return true;
    }
    let mut bytes = [0u8; 4];
    let _ = getrandom::fill(&mut bytes);

    (u32::from_le_bytes(bytes) as f64 / u32::MAX as f64) < rate
}

fn within_budget() -> bool {
    static SENT: Mutex<(i64, u32)> = Mutex::new((0, 0));

    let minute = laravel::now().timestamp().as_second() / 60;
    let Ok(mut sent) = SENT.lock() else {
        return false;
    };
    if sent.0 != minute {
        *sent = (minute, 0);
    }
    sent.1 += 1;

    sent.1 <= PER_MINUTE
}

#[cfg(test)]
mod tests {
    use super::{Dsn, scrub};

    #[test]
    fn dsns_give_the_envelope_endpoint_and_origin() {
        let dsn = Dsn::parse("https://abc123@o42.ingest.sentry.io/4507").unwrap();
        assert_eq!(dsn.origin, "https://o42.ingest.sentry.io");
        assert_eq!(
            dsn.endpoint,
            "https://o42.ingest.sentry.io/api/4507/envelope/?sentry_key=abc123&sentry_version=7"
        );

        let self_hosted = Dsn::parse("https://key@errors.example.com:8443/sentry/7").unwrap();
        assert_eq!(
            self_hosted.endpoint,
            "https://errors.example.com:8443/sentry/api/7/envelope/?sentry_key=key&sentry_version=7"
        );

        for invalid in [
            "",
            "not a url",
            "https://sentry.io/1",
            "ftp://k@host/1",
            "https://k@host/",
        ] {
            assert_eq!(Dsn::parse(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn personal_data_and_secrets_are_scrubbed() {
        let scrubbed = scrub(
            "user ada@example.com failed: password=hunter2 token: abc Authorization: Bearer eyJhbGciOiJIUzI1NiJ9 \
             postgres://cms:secret@db/cms key 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b (page 42 not found)",
        );

        for leaked in [
            "ada@example.com",
            "hunter2",
            "abc",
            "eyJhbGciOiJIUzI1NiJ9",
            "cms:secret",
            "9f86d081884c7d65",
        ] {
            assert!(!scrubbed.contains(leaked), "{leaked} leaked: {scrubbed}");
        }
        assert!(scrubbed.contains("[email]"));
        assert!(scrubbed.contains("postgres://[redacted]@db/cms"));
        assert!(
            scrubbed.contains("(page 42 not found)"),
            "ordinary words stay: {scrubbed}"
        );
    }
}
