mod handle_inertia_requests;

use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::view;

use crate::config::cms::{AppRole, Cms};
use crate::http::handlers::impersonations::{self, IMPERSONATOR};
use crate::http::precognition::{self, is_precognitive};
use crate::models::{Permission, User};
use crate::support::realtime;
use crate::support::{fonts, settings};

pub use handle_inertia_requests::HandleInertiaRequests;

/// How long a password confirmation lasts before sensitive actions ask again.
pub const PASSWORD_CONFIRMATION_SECONDS: i64 = 3 * 60 * 60;
pub const PASSWORD_CONFIRMED_AT: &str = "auth.password_confirmed_at";

#[middleware]
pub async fn require_permission(
    auth: Auth<User>,
    request: Request,
    next: Next,
    permission: Permission,
) -> laravel::Result<Response> {
    let allowed = match auth.user().await? {
        Some(user) => user.can_do(permission).await?,
        None => false,
    };

    laravel::abort_unless(allowed, 403)?;

    Ok(next.run(request).await)
}

/// Staff must confirm 2FA before they reach the admin panel (when `REQUIRE_STAFF_2FA` is on)...
#[middleware]
pub async fn require_staff_two_factor(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let enforced = laravel::config().section::<Cms>().require_staff_two_factor;

    if enforced
        && let Some(user) = auth.user().await?
        && !user.has_two_factor()
        && user.is_staff().await?
    {
        return Ok(Redirect::to("/settings/two-factor")
            .with("status", "Set up two-factor authentication to use the admin panel.")
            .into_response());
    }

    Ok(next.run(request).await)
}

/// "Sudo mode": sensitive actions need a password confirmed within the last three hours. Browsers go
/// to `/confirm-password` and come back; JSON clients get `423 Locked`.
///
/// A live-validation (Precognition) check without a recent confirmation gets an empty "valid"
/// answer and never reaches the handler: most protected handlers don't stop early for Precognition,
/// so letting the header through would skip the password check entirely.
#[middleware]
pub async fn require_password(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    if password_recently_confirmed(&session) {
        return Ok(next.run(request).await);
    }

    if is_precognitive(&request) {
        return Ok(precognition::success());
    }

    if request.wants_json() {
        laravel::abort!(423);
    }

    if request.method().as_str() == "GET" {
        session.put("url.intended", request.full_url());
    } else if let Some(referer) = request.header("referer") {
        session.put("url.intended", referer.to_owned());
    }

    Ok(Redirect::to("/confirm-password").into_response())
}

pub fn password_recently_confirmed(session: &Session) -> bool {
    session
        .get::<i64>(PASSWORD_CONFIRMED_AT)
        .is_some_and(|at| laravel::now().timestamp().as_second() - at < PASSWORD_CONFIRMATION_SECONDS)
}

#[middleware]
pub async fn ensure_account_is_active(
    auth: Auth<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(next.run(request).await);
    };

    if user.is_suspended() {
        auth.logout().await?;

        return Ok(Redirect::to("/login")
            .with("status", "This account has been suspended.")
            .into_response());
    }

    if !impersonations::still_allowed(&session, &user).await? {
        session.forget(IMPERSONATOR);
        auth.logout().await?;

        return Ok(Redirect::to("/login")
            .with("status", "Your session viewing the site as a customer has ended.")
            .into_response());
    }

    Ok(next.run(request).await)
}

/// The font tags the root views put in `<head>` (see `support::fonts`), for the fonts chosen in
/// Settings.
#[middleware]
pub async fn share_fonts(request: Request, next: Next) -> laravel::Result<Response> {
    let site = settings::current().await?;
    if let Some(head) = fonts::head(&site.body_font, &site.heading_font) {
        view::share("fonts", head);
    }

    Ok(next.run(request).await)
}

fn is_immutable_asset(path: &str) -> bool {
    path.starts_with("/build/assets/") || path.starts_with("/storage/media/")
}

#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    let app = &laravel::config().app;
    let admin = AppRole::current().is_admin_path(request.path());

    let nonce = laravel::str::random(32);

    view::use_csp_nonce(&nonce);

    let path = request.path().to_owned();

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

    // Built assets have content-hashed names and media files are never rewritten (each upload gets
    // its own folder), so browsers and CDNs may keep both for a year...
    let response = match is_immutable_asset(&path) && response.status().is_success() {
        true => response.with_header("cache-control", "public, max-age=31536000, immutable"),
        false => response,
    };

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

    // A CDN for media and/or built assets is the only other origin pages load from. Scripts need no
    // entry: they're trusted by nonce wherever they're served from...
    let cms = laravel::config().section::<Cms>().clone();
    let asset_origin = cms
        .asset_origin()
        .map(|origin| format!(" {origin}"))
        .unwrap_or_default();
    let media_origin = cms
        .media_origin()
        .map(|origin| format!(" {origin}"))
        .unwrap_or_default();
    let img_src = format!("'self' data:{media_origin}{asset_origin}");
    let font_src = format!("'self'{asset_origin}");
    let style_src = format!("{style_src}{asset_origin}");
    // Live updates open a WebSocket to the Reverb server, which usually has its own host or port.
    let connect_src = match realtime::client() {
        Some(client) => format!("'self' {}", client.websocket_origin()),
        None => "'self'".to_owned(),
    };

    let response = response.with_header(
        "content-security-policy",
        format!(
            "default-src 'self'; script-src 'nonce-{nonce}' 'strict-dynamic'; style-src {style_src}; \
             img-src {img_src}; font-src {font_src}; connect-src {connect_src}; object-src 'none'; base-uri 'self'; \
             form-action 'self'; frame-ancestors 'none'"
        ),
    );

    if app.url.to_string().starts_with("https://") {
        return response.with_header("strict-transport-security", "max-age=31536000; includeSubDomains");
    }

    response
}
