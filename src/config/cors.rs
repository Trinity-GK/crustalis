use laravel::config;
use laravel::config::cors::{Allowed, Cors};
use laravel::time::ToSpan;

#[config::section]
fn cors() -> Cors {
    Cors {
        // The API, and the OAuth discovery documents AI clients read before signing in (public,
        // without cookies).
        paths: vec!["api/*".to_owned(), ".well-known/oauth-*".to_owned()],
        methods: Allowed::Any,
        origins: Allowed::Any,
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        // A 401 from /api/mcp says where to sign in.
        exposed_headers: vec![laravel::http::header::WWW_AUTHENTICATE],
        max_age: Some(0.seconds().into()),
        credentials: false,
    }
}
