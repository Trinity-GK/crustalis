mod handle_inertia_requests;

use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::view;

use crate::config::cms::{AppRole, Cms};
use crate::models::{Role, User};

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn require_role(auth: Auth<User>, request: Request, next: Next, role: Role) -> laravel::Result<Response> {
    let user = auth.user().await?;

    laravel::abort_unless(user.is_some_and(|user| user.role >= role), 403)?;

    Ok(next.run(request).await)
}

/// Staff must confirm 2FA before they reach the admin panel (when `REQUIRE_STAFF_2FA` is on)...
#[middleware]
pub async fn require_staff_two_factor(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let enforced = laravel::config().section::<Cms>().require_staff_two_factor;

    if enforced
        && auth
            .user()
            .await?
            .is_some_and(|user| user.is_staff() && !user.has_two_factor())
    {
        return Ok(Redirect::to("/settings/two-factor")
            .with("status", "Set up two-factor authentication to use the admin panel.")
            .into_response());
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn ensure_account_is_active(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if auth.user().await?.is_some_and(|user| user.is_suspended()) {
        auth.logout().await?;

        return Ok(Redirect::to("/login")
            .with("status", "This account has been suspended.")
            .into_response());
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    let app = &laravel::config().app;
    let admin = AppRole::current().is_admin_path(request.path());

    let nonce = laravel::str::random(32);

    view::use_csp_nonce(&nonce);

    let response = next
        .run(request)
        .await
        .with_header("x-frame-options", "DENY")
        .with_header("referrer-policy", "strict-origin-when-cross-origin")
        .with_header(
            "permissions-policy",
            "camera=(), microphone=(), geolocation=(), payment=()",
        )
        .with_header("cross-origin-opener-policy", "same-origin");

    // Vite's dev server injects styles and a websocket client, so the strict policy only applies outside debug mode...
    if app.debug {
        return response;
    }

    // Nuxt UI injects its color variables in a runtime <style> tag, so only the admin allows inline styles.
    // The public site keeps styles nonce-only too...
    let style_src = match admin {
        true => "'self' 'unsafe-inline'".to_owned(),
        false => format!("'self' 'nonce-{nonce}'"),
    };

    let response = response.with_header(
        "content-security-policy",
        format!(
            "default-src 'self'; script-src 'nonce-{nonce}' 'strict-dynamic'; style-src {style_src}; \
             img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'self'; \
             form-action 'self'; frame-ancestors 'none'"
        ),
    );

    if app.url.to_string().starts_with("https://") {
        return response.with_header("strict-transport-security", "max-age=31536000; includeSubDomains");
    }

    response
}
