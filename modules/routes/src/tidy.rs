//! Mistyped addresses: when nothing answers a content item's address, the same address in
//! lowercase, without doubled slashes or a trailing slash, is tried, and when a live item is there
//! the visitor is redirected to it. Like the redirects module's, this only acts on a 404, so it
//! never costs a working page anything and can't hide one; and an address that leads nowhere stays
//! a 404 (for the 404 log) instead of becoming a redirect to another 404.

use laravel::http::{Next, middleware};
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::modules::settings;
use cms_module_pages::site::pages;
use cms_module_pages::support::{addresses, content_types};

#[middleware]
pub async fn tidy_addresses(request: Request, next: Next) -> laravel::Result<Response> {
    let readable = matches!(request.method().as_str(), "GET" | "HEAD");
    let path = request.path().to_owned();
    let query = request.uri().query().map(str::to_owned);

    let response = next.run(request).await;

    let role = AppRole::current();
    if !crate::enabled()
        || response.status().as_u16() != 404
        || !readable
        || !role.serves_site()
        || role.is_admin_path(&path)
    {
        return Ok(response);
    }
    let Some(tidy) = tidied(&path) else {
        return Ok(response);
    };
    if !settings::of("routes".to_owned()).await?.toggle("tidy") || !pages::answers(&tidy).await? {
        return Ok(response);
    }

    let to = match query {
        Some(query) if !query.is_empty() => format!("{tidy}?{query}"),
        _ => tidy,
    };
    Ok(Redirect::to(to).permanent().into_response())
}

/// The content address `path` (one starting with a type's prefix, or a language and a type's
/// prefix) tidied, when that changes it: doubled slashes collapsed, a trailing slash dropped, and in
/// lowercase unless it's percent-encoded. Always a path on this site: browsers read
/// `/\host` as another site, so a path with a backslash or anything but visible ASCII is left alone.
fn tidied(path: &str) -> Option<String> {
    if !path.chars().all(|c| c.is_ascii_graphic() && c != '\\') {
        return None;
    }
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    if !is_content_address(&parts) {
        return None;
    }
    let mut tidy = format!("/{}", parts.join("/"));
    if !tidy.contains('%') {
        tidy = tidy.to_ascii_lowercase();
    }

    (tidy != path).then_some(tidy)
}

fn is_content_address(parts: &[&str]) -> bool {
    let is_prefix = |part: &str| content_types::by_prefix(&part.to_ascii_lowercase()).is_some();
    match parts {
        [first, ..] if is_prefix(first) => true,
        [first, second, ..] => addresses::locale_of(&first.to_ascii_lowercase()).is_some() && is_prefix(second),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_11_tidying_never_leads_off_the_site() {
        for path in [
            "//\\evil.example",
            "/\\/evil.example/",
            "/pages/ welcome/",
            "/pages/caf\u{e9}/",
        ] {
            assert_eq!(tidied(path), None, "{path}");
        }
    }
}
