use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

use cms_kernel::config::cms::AppRole;

/// A limit staff set: each visitor (a signed-in person, or an IP address) may ask for `path` at most
/// `max_requests` times per `per`. See `limits` for how requests find their rule.
#[model(table = "rate_limits", hooks)]
#[derive(TS)]
#[ts(export)]
pub struct RateLimit {
    pub id: u64,
    #[default]
    pub site_id: u64,
    /// `/contact`, `/blog/*` (the address and everything under it) or `/*` (the whole site).
    pub path: String,
    /// `any`, `get` or `post`.
    pub method: String,
    pub max_requests: i64,
    /// `minute`, `hour` or `day`.
    pub per: String,
    pub note: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(RateLimit);

pub const METHODS: [&str; 3] = ["any", "get", "post"];
pub const PERIODS: [&str; 3] = ["minute", "hour", "day"];

/// The most a rule may allow per period, and so the least it can hold back.
pub const MAX_REQUESTS: i64 = 100_000;

/// Paths no rule may touch: the admin, the API (it runs outside the site's middleware and has its
/// own limits), and what every page needs to load and stay connected (scripts, styles, images, the
/// WebSocket, health checks). A `/*` rule passes them by.
const PROTECTED_PREFIXES: [&str; 11] = [
    "/admin",
    "/api",
    "/build",
    "/storage",
    "/img",
    "/icons",
    "/broadcasting",
    "/up",
    "/health",
    "/sw.js",
    "/favicon.ico",
];

impl RateLimit {
    /// Whether the rule covers a request for `path` (already normalized) with `method`.
    pub fn covers(&self, path: &str, method: &str) -> bool {
        let method_matches = match self.method.as_str() {
            "get" => matches!(method, "GET" | "HEAD"),
            "post" => !matches!(method, "GET" | "HEAD" | "OPTIONS"),
            _ => true,
        };
        method_matches && pattern_covers(&self.path, path)
    }

    /// How specific the rule is: an exact address beats a `/*` pattern, a longer pattern a shorter
    /// one, and a rule for one method one for any.
    pub fn specificity(&self) -> (bool, usize, bool) {
        (!self.path.ends_with('*'), self.path.len(), self.method != "any")
    }

    /// The rule as the framework's limit.
    pub fn limit(&self) -> laravel::rate_limit::Limit {
        use laravel::rate_limit::Limit;
        let max = u32::try_from(self.max_requests).unwrap_or(u32::MAX).max(1);
        match self.per.as_str() {
            "hour" => Limit::per_hour(max),
            "day" => Limit::per_day(max),
            _ => Limit::per_minute(max),
        }
    }
}

/// Whether `pattern` (`/a`, `/a/*` or `/*`) covers `path`.
pub fn pattern_covers(pattern: &str, path: &str) -> bool {
    match pattern.strip_suffix("/*") {
        Some("") => true,
        Some(prefix) => path == prefix || path.starts_with(&format!("{prefix}/")),
        None => path == pattern,
    }
}

/// A request path as rules compare it: decoded (the pages behind `/%62log` are `/blog`'s), with
/// repeated slashes as one, and no query or trailing slash.
pub fn request_path(raw: &str) -> String {
    let path = raw.split(['?', '#']).next().unwrap_or(raw);
    let decoded = percent_encoding::percent_decode_str(path).decode_utf8_lossy();
    let mut path = String::with_capacity(decoded.len());
    for character in decoded.chars() {
        if !(character == '/' && path.ends_with('/')) {
            path.push(character);
        }
    }
    if path.len() > 1 {
        path.truncate(path.trim_end_matches('/').len());
    }
    path
}

/// A pattern as staff typed it, tidied (`/blog/` → `/blog`, `/blog*` → `/blog/*`), or `None` when it
/// isn't a path on this site.
pub fn normalize_pattern(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if !raw.starts_with('/')
        || raw.starts_with("//")
        || raw.contains(['\\', '?', '#'])
        || raw.chars().any(char::is_whitespace)
    {
        return None;
    }
    let (base, wildcard) = match raw.strip_suffix('*') {
        Some(base) => (base.trim_end_matches('/'), true),
        None => (raw, false),
    };
    if base.contains('*') {
        return None;
    }
    let base = match base.len() > 1 {
        true => base.trim_end_matches('/'),
        false => base,
    };
    let pattern = match wildcard {
        true => format!("{}/*", if base == "/" { "" } else { base }),
        false => base.to_owned(),
    };

    (pattern.chars().count() <= 255).then_some(pattern)
}

/// Whether `path` is one no rule may limit.
pub fn is_protected(path: &str) -> bool {
    AppRole::All.is_admin_path(path)
        || PROTECTED_PREFIXES
            .iter()
            .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}/")))
}

/// Whether a pattern only covers protected paths, so a rule for it could never apply.
pub fn only_protected(pattern: &str) -> bool {
    let base = pattern.strip_suffix("/*").unwrap_or(pattern);
    !base.is_empty() && is_protected(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_compared_decoded() {
        assert_eq!(request_path("/%62log/a-post?x=1"), "/blog/a-post");
        assert_eq!(request_path("//contact//"), "/contact");
        assert_eq!(request_path("/"), "/");
    }

    #[test]
    fn patterns_are_tidied() {
        assert_eq!(normalize_pattern("/contact/").as_deref(), Some("/contact"));
        assert_eq!(normalize_pattern("/blog*").as_deref(), Some("/blog/*"));
        assert_eq!(normalize_pattern("/blog/*").as_deref(), Some("/blog/*"));
        assert_eq!(normalize_pattern("/*").as_deref(), Some("/*"));
        assert_eq!(normalize_pattern("*").as_deref(), None);
        assert_eq!(normalize_pattern("/").as_deref(), Some("/"));
        for bad in [
            "contact",
            "//evil.example",
            "/a b",
            "/a?b",
            "/a/*/b",
            "https://x.example/",
        ] {
            assert_eq!(normalize_pattern(bad), None, "{bad}");
        }
    }

    #[test]
    fn patterns_cover_their_paths() {
        assert!(pattern_covers("/*", "/anything/at/all"));
        assert!(pattern_covers("/blog/*", "/blog"));
        assert!(pattern_covers("/blog/*", "/blog/a-post"));
        assert!(!pattern_covers("/blog/*", "/blogroll"));
        assert!(pattern_covers("/contact", "/contact"));
        assert!(!pattern_covers("/contact", "/contact/thanks"));
    }

    #[test]
    fn the_admin_and_assets_are_protected() {
        for path in ["/admin", "/admin/pages", "/build/app.js", "/storage/x.png", "/up"] {
            assert!(is_protected(path), "{path}");
        }
        for path in ["/", "/contact", "/login", "/administrator-guide", "/apiary"] {
            assert!(!is_protected(path), "{path}");
        }
        assert!(is_protected("/api/pages"));
        assert!(only_protected("/admin/*"));
        assert!(only_protected("/api/*"));
        assert!(!only_protected("/*"));
    }
}
