//! The client's IP address and user agent for the current request, kept in the (hidden) request
//! context so the audit log can read them from listeners and helpers without a `Request`.

use laravel::context;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

const IP: &str = "client_ip";
const USER_AGENT: &str = "client_user_agent";

#[middleware]
pub async fn capture_request_info(request: Request, next: Next) -> Response {
    context::add_hidden(IP, request.ip().to_string());

    if let Some(agent) = request.header("user-agent") {
        context::add_hidden(USER_AGENT, agent.chars().take(500).collect::<String>());
    }

    next.run(request).await
}

pub fn ip() -> Option<String> {
    context::get_hidden(IP)
}

pub fn user_agent() -> Option<String> {
    context::get_hidden(USER_AGENT)
}

/// A short, human label for a user agent, like "Firefox on Windows".
pub fn describe_user_agent(agent: &str) -> String {
    let browser = [
        ("Edg/", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
        ("curl/", "curl"),
    ]
    .into_iter()
    .find(|(needle, _)| agent.contains(needle))
    .map_or("Unknown browser", |(_, name)| name);

    let platform = [
        ("Windows", "Windows"),
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Mac OS X", "macOS"),
        ("Linux", "Linux"),
    ]
    .into_iter()
    .find(|(needle, _)| agent.contains(needle))
    .map_or("an unknown device", |(_, name)| name);

    format!("{browser} on {platform}")
}

/// `path` with every segment that looks like a secret token (a reset, sign-in, preview or
/// unsubscribe link's) replaced by `{token}`, for anything that stores or shows paths.
pub fn without_tokens(path: &str) -> String {
    path.split('/')
        .map(|segment| match is_token(segment) {
            true => "{token}",
            false => segment,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Whether `path` has a segment that looks like a secret token.
pub fn has_token(path: &str) -> bool {
    path.split('/').any(is_token)
}

/// Long, with letters and digits and nothing else: random tokens look like this, slugs don't
/// (they're words joined by hyphens).
fn is_token(segment: &str) -> bool {
    segment.len() >= 20
        && segment.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && segment.chars().any(|c| c.is_ascii_digit())
        && segment.chars().any(|c| c.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::describe_user_agent;
    use super::{has_token, without_tokens};

    #[test]
    fn describes_common_user_agents() {
        assert_eq!(
            describe_user_agent(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36"
            ),
            "Chrome on Windows"
        );
        assert_eq!(
            describe_user_agent(
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit Version/18.0 Safari/604.1"
            ),
            "Safari on iPhone"
        );
        assert_eq!(describe_user_agent("curl/8.5.0"), "curl on an unknown device");
    }

    #[test]
    fn tokens_are_taken_out_of_paths() {
        assert_eq!(
            without_tokens("/reset-password/3f9a1c0b7e2d4a6f8b1c3e5d7a9f0b2c"),
            "/reset-password/{token}"
        );
        assert_eq!(
            without_tokens("/preview/Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4z"),
            "/preview/{token}"
        );
        assert_eq!(
            without_tokens("/pages/my-long-page-title-from-2026"),
            "/pages/my-long-page-title-from-2026"
        );
        assert_eq!(without_tokens("/tags/rust"), "/tags/rust");
        assert!(has_token("/newsletter/unsubscribe/k3J9x2LqP0aZ7mW4vB8nR1tY"));
        assert!(!has_token("/pages/about"));
    }
}
