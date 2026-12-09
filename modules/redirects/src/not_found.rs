//! What happens when nothing on the public site answers a path: a redirect staff added for it
//! (`SiteRedirect`) sends the visitor on, otherwise the 404 is counted for Admin → Not found.
//! Redirects only apply where nothing else answers, so they never cost a live page a lookup and
//! can't hide one; renamed pages have their own redirects (`PageRedirect`).

use laravel::http::{Next, middleware};
use laravel::prelude::*;

use cms_kernel::config::cms::AppRole;
use cms_kernel::support::bots;

use crate::models::{NotFoundPath, SiteRedirect, normalize_path};

#[middleware]
pub async fn redirect_or_log_not_found(request: Request, next: Next) -> laravel::Result<Response> {
    let readable = matches!(request.method().as_str(), "GET" | "HEAD");
    let path = request.path().to_owned();
    let bot = bots::is_bot(request.header("user-agent").unwrap_or_default());

    let response = next.run(request).await;

    if !crate::enabled() || response.status().as_u16() != 404 || !readable || AppRole::current().is_admin_path(&path) {
        return Ok(response);
    }
    let Some(path) = normalize_path(&path) else {
        return Ok(response);
    };

    if let Some(redirect) = SiteRedirect::for_path(&path).await? {
        redirect.hit().await?;
        let to = Redirect::to(&redirect.to);
        let to = match redirect.status {
            301 => to.permanent(),
            _ => to,
        };
        return Ok(to.into_response());
    }

    if !bot && let Err(error) = NotFoundPath::record(&path).await {
        tracing::warn!(%error, "a 404 couldn't be counted");
    }

    Ok(response)
}
