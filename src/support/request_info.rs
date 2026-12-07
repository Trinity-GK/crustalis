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

#[cfg(test)]
mod tests {
    use super::describe_user_agent;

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
}
