use laravel::http::{Next, middleware};
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;

/// Sends visitors on an old address of imported content (`/?p=12`, `/2020/01/hello-world/`) to
/// the page it became. Looked up only for those query strings and for addresses that would 404.
#[middleware]
pub async fn imported_redirects(request: Request, next: Next) -> laravel::Result<Response> {
    if !crate::enabled()
        || request.method() != laravel::http::Method::GET
        || AppRole::current().is_admin_path(request.path())
    {
        return Ok(next.run(request).await);
    }

    let path = request.path().to_owned();
    let query = request.uri().query().map(str::to_owned);
    let wordpress_id = query.as_deref().and_then(|query| {
        query.split('&').find_map(|pair| match pair.split_once('=') {
            Some((key @ ("p" | "page_id"), id)) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => {
                Some(format!("/?{key}={id}"))
            }
            _ => None,
        })
    });
    if path == "/"
        && let Some(old) = wordpress_id
        && let Some(target) = crate::importing::redirect_for(&old).await?
    {
        return Ok(Redirect::to(target).permanent().into_response());
    }

    let response = next.run(request).await;
    if response.status() != laravel::http::StatusCode::NOT_FOUND {
        return Ok(response);
    }

    let toggled = match path.strip_suffix('/') {
        Some(without) if !without.is_empty() => without.to_owned(),
        _ => format!("{path}/"),
    };
    let mut candidates = vec![path.clone(), toggled];
    if let Some(query) = query {
        candidates.insert(0, format!("{path}?{query}"));
    }
    for candidate in candidates {
        if let Some(target) = crate::importing::redirect_for(&candidate).await? {
            return Ok(Redirect::to(target).permanent().into_response());
        }
    }

    Ok(response)
}
