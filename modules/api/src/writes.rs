//! What the API checks before any write, whatever the scope: that a page in a browser may write
//! from where it is (Admin → Settings → API → Browser apps), and that neither the token or app nor
//! the site has written too much this minute. Reads aren't counted here; the per-person throttle
//! in [`crate::guarded`] counts both.

use laravel::axum::http::Method;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use cms_kernel::support::sites;

use crate::guard::{self, Credential};
use crate::settings::ApiSettings;
use crate::tokens::say;

pub fn is_write(method: &Method) -> bool {
    matches!(*method, Method::POST | Method::PUT | Method::PATCH | Method::DELETE)
}

#[middleware]
pub async fn writes(request: Request, next: Next) -> laravel::Result<Response> {
    if !is_write(request.method()) {
        return Ok(next.run(request).await);
    }
    let settings = ApiSettings::of_site().await?;

    // Browsers send `Origin` with every write; servers and native apps don't.
    if let Some(origin) = request.header("origin").map(str::to_ascii_lowercase)
        && origin != request.origin().to_ascii_lowercase()
        && !settings.allows_origin(&origin)
    {
        return Err(laravel::abort_with(
            403,
            say(
                "This site doesn't let pages on :origin write through the API.",
                &[("origin", &origin)],
            ),
        ));
    }

    let caller = match guard::credential() {
        Some(Credential::Token(id)) => format!("token:{id}"),
        Some(Credential::App(id)) => format!("app:{id}"),
        None => return Ok(next.run(request).await),
    };
    let own = (format!("api-writes|{caller}"), per_minute(settings.writes_per_minute));
    let site = (
        format!("api-site-writes|site:{}", sites::current_id()),
        per_minute(settings.site_writes_per_minute),
    );
    // A token over its own limit mustn't use up the site's, nor a write the site refuses the
    // token's.
    rate_limit::check(&own.0, own.1).await??;
    rate_limit::attempt(&site.0, site.1).await??;
    rate_limit::attempt(&own.0, own.1).await??;

    Ok(next.run(request).await)
}

fn per_minute(max: i64) -> Limit {
    Limit::per_minute(u32::try_from(max.max(1)).unwrap_or(u32::MAX))
}
