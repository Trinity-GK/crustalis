//! Where browsers send Content-Security-Policy violations (`report-to` and the older `report-uri`).
//! Anyone can post here, so a body is capped, rate-limited, and reduced to a few fields before it's
//! counted (`CspReport`). Malformed reports are dropped quietly: browsers don't retry.

use laravel::prelude::*;
use serde_json::Value;

use crate::models::{CspReport, Violation};

/// Reports read from one request at most; the Reporting API batches them.
const MAX_PER_REQUEST: usize = 20;

pub async fn store(request: Request) -> laravel::Result<StatusCode> {
    let content_type = request.header("content-type").unwrap_or_default().to_ascii_lowercase();
    let body = request.content().map(|bytes| bytes.to_vec()).unwrap_or_default();

    for violation in parse(&content_type, &body) {
        CspReport::record(&violation).await?;
    }

    Ok(StatusCode::NO_CONTENT)
}

/// The violations in a body of either format: `application/csp-report` (one object under
/// `csp-report`, from `report-uri`) or `application/reports+json` (a list, from `report-to`).
pub fn parse(content_type: &str, body: &[u8]) -> Vec<Violation> {
    let Ok(json) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };

    let reports: Vec<&Value> = if content_type.starts_with("application/csp-report") {
        json.get("csp-report").into_iter().collect()
    } else if content_type.starts_with("application/reports+json") {
        json.as_array()
            .into_iter()
            .flatten()
            .filter(|report| report["type"] == "csp-violation")
            .map(|report| &report["body"])
            .collect()
    } else {
        Vec::new()
    };

    reports
        .into_iter()
        .take(MAX_PER_REQUEST)
        .filter_map(violation)
        .collect()
}

fn violation(report: &Value) -> Option<Violation> {
    let field = |names: &[&str]| names.iter().find_map(|name| report[*name].as_str());

    let directive = field(&["effectiveDirective", "effective-directive", "violated-directive"])?
        .split_whitespace()
        .next()?
        .to_ascii_lowercase();
    if directive.len() > 60 || !directive.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
        return None;
    }

    let document = field(&["documentURL", "document-uri"])?;
    let blocked = field(&["blockedURL", "blocked-uri"]).unwrap_or_default();

    Some(Violation {
        directive,
        blocked: clip(&blocked_source(blocked)),
        document_path: clip(&path_of(document)?),
    })
}

/// What was blocked, without anything that could identify a visitor: a URL becomes its origin,
/// `data:`/`blob:` their scheme, and keywords such as `inline` or `eval` stay as they are.
fn blocked_source(blocked: &str) -> String {
    match url::Url::parse(blocked) {
        Ok(url) if url.has_host() => url.origin().ascii_serialization(),
        Ok(url) => format!("{}:", url.scheme()),
        Err(_) => blocked
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect(),
    }
}

/// The document's path only, without tokens: query strings, fragments and segments such as a
/// reset link's can carry secrets that staff reading reports mustn't see.
fn path_of(document: &str) -> Option<String> {
    url::Url::parse(document)
        .ok()
        .map(|url| cms_kernel::support::request_info::without_tokens(url.path()))
}

fn clip(text: &str) -> String {
    text.chars().take(255).collect()
}

#[cfg(test)]
mod tests {
    use super::{blocked_source, parse};

    #[test]
    fn report_uri_bodies_are_read() {
        let body = br#"{"csp-report":{"document-uri":"https://example.test/pages/about?token=secret",
            "violated-directive":"script-src-elem","effective-directive":"script-src-elem",
            "blocked-uri":"https://evil.example/x.js?id=1","source-file":"https://example.test/"}}"#;

        let violations = parse("application/csp-report", body);

        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].directive, "script-src-elem");
        assert_eq!(violations[0].blocked, "https://evil.example");
        assert_eq!(violations[0].document_path, "/pages/about");
    }

    #[test]
    fn reporting_api_batches_are_read() {
        let body = br#"[
            {"type":"csp-violation","url":"https://example.test/","body":{"documentURL":"https://example.test/blog",
             "effectiveDirective":"style-src-attr","blockedURL":"inline","disposition":"enforce"}},
            {"type":"deprecation","body":{"id":"x"}}
        ]"#;

        let violations = parse("application/reports+json", body);

        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].directive, "style-src-attr");
        assert_eq!(violations[0].blocked, "inline");
        assert_eq!(violations[0].document_path, "/blog");
    }

    #[test]
    fn tokens_in_the_path_are_left_out() {
        let body =
            br#"{"csp-report":{"document-uri":"https://example.test/reset-password/3f9a1c0b7e2d4a6f8b1c3e5d7a9f0b2c",
            "violated-directive":"img-src","effective-directive":"img-src","blocked-uri":"inline"}}"#;

        assert_eq!(
            parse("application/csp-report", body)[0].document_path,
            "/reset-password/{token}"
        );
    }

    #[test]
    fn anything_else_is_ignored() {
        assert!(parse("application/json", br#"{"csp-report":{}}"#).is_empty());
        assert!(parse("application/csp-report", b"not json").is_empty());
        assert!(
            parse(
                "application/csp-report",
                br#"{"csp-report":{"violated-directive":"img-src"}}"#
            )
            .is_empty()
        );
        assert!(
            parse(
                "application/csp-report",
                br#"{"csp-report":{"document-uri":"https://a.test/","violated-directive":"<script>"}}"#
            )
            .is_empty()
        );
    }

    #[test]
    fn blocked_sources_keep_no_details() {
        assert_eq!(blocked_source("data:image/png;base64,AAAA"), "data:");
        assert_eq!(blocked_source("blob:https://a.test/uuid"), "blob:");
        assert_eq!(blocked_source("eval"), "eval");
        assert_eq!(
            blocked_source("wss://live.example:6001/app?key=k"),
            "wss://live.example:6001"
        );
    }
}
