mod handle_inertia_requests;

use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::view;

use crate::config::cms::{AppRole, Cms};
use crate::http::handlers::impersonations;
use crate::http::precognition::{self, is_precognitive};
use crate::models::{Permission, User};
use crate::support::i18n::Bundle;
use crate::support::image_providers::ImageConfig;
use crate::support::{consent, realtime, turnstile};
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
    if let Some(user) = auth.user().await?
        && user.owes_two_factor().await?
    {
        return Ok(Redirect::to("/settings/two-factor")
            .with("status", "Set up two-factor authentication to use the admin panel.")
            .into_response());
    }

    Ok(next.run(request).await)
}

/// Accounts must confirm their email address before they're used (when
/// `REQUIRE_EMAIL_VERIFICATION` is on): browsers go to `/verify-email` and come back once the link
/// is opened; JSON clients get `403`.
#[middleware]
pub async fn require_verified_email(
    auth: Auth<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    use laravel::auth::MustVerifyEmail;

    let required = laravel::config().section::<Cms>().require_email_verification;
    let unverified = match auth.user().await? {
        Some(user) => !user.has_verified_email(),
        None => false,
    };

    if !required || !unverified {
        return Ok(next.run(request).await);
    }

    if request.wants_json() {
        laravel::abort!(403);
    }

    if request.method().as_str() == "GET" {
        session.put("url.intended", local_path(&request.full_url()));
    }

    Ok(Redirect::to("/verify-email").into_response())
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

    // Only a path on this site is kept, so where the user lands after confirming can't be steered
    // elsewhere by a Host or Referer header.
    let back = match request.method().as_str() {
        "GET" => Some(request.full_url()),
        _ => request.header("referer").map(str::to_owned),
    };
    if let Some(back) = back {
        session.put("url.intended", local_path(&back));
    }

    Ok(Redirect::to("/confirm-password").into_response())
}

/// The path and query of `url`, or `/` when that isn't a plain path on this site.
fn local_path(url: &str) -> String {
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("/", |at| &rest[at..]),
        None => url,
    };

    match path.starts_with('/') && !path.starts_with("//") && !path.starts_with("/\\") {
        true => path.to_owned(),
        false => "/".to_owned(),
    }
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
        impersonations::end(&session)?;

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

/// Files other sites may embed: built assets, uploads, image sizes (in feed readers' pages) and
/// Open Graph cards.
fn is_public_resource(path: &str) -> bool {
    is_immutable_asset(path) || path.starts_with("/img/") || path.starts_with("/og/")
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
    // Everything else is per visitor (session cookie, CSRF token, maybe a signed-in user's data), so
    // a CDN or shared proxy must never keep it, whatever "cache everything" rule it's given.
    // Handlers that are safe to share (the sitemap, say) set their own header.
    // Other origins may only embed the public files: an asset CDN serves the built scripts from its
    // own host, and feed readers and shared links load images. Pages and JSON stay same-origin
    // (ZAP 90004).
    let response = response.with_header(
        "cross-origin-resource-policy",
        match is_public_resource(&path) {
            true => "cross-origin",
            false => "same-origin",
        },
    );

    let response = if is_immutable_asset(&path) && response.status().is_success() {
        response.with_header("cache-control", "public, max-age=31536000, immutable")
    } else if response.headers().contains_key("cache-control") {
        response
    } else {
        response.with_header("cache-control", "private, no-cache")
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
    let media_origin = [cms.media_origin(), laravel::config().section::<ImageConfig>().origin()]
        .into_iter()
        .flatten()
        .map(|origin| format!(" {origin}"))
        .collect::<String>();
    // Third-party scripts a visitor may agree to (support::consent) report to their own origins,
    // often with an image beacon. Only on the site, and only while such scripts are active.
    let script_origins = match admin {
        true => String::new(),
        false => consent::config()
            .await
            .ok()
            .flatten()
            .map(|config| config.origins.iter().map(|origin| format!(" {origin}")).collect())
            .unwrap_or_default(),
    };
    // Origins installed modules declare for this service (src/modules/mod.rs).
    let modules = crate::modules::csp(match admin {
        true => Bundle::Admin,
        false => Bundle::Site,
    });
    let joined = |origins: &[String]| origins.iter().map(|origin| format!(" {origin}")).collect::<String>();
    let img_src = format!(
        "'self' data:{media_origin}{asset_origin}{script_origins}{}",
        joined(&modules.img)
    );
    let font_src = format!("'self'{asset_origin}{}", joined(&modules.font));
    let style_src = format!("{style_src}{asset_origin}");
    // Live updates open a WebSocket to the Reverb server, which usually has its own host or port.
    let connect_src = match realtime::client() {
        Some(client) => format!("'self' {}{script_origins}", client.websocket_origin()),
        None => format!("'self'{script_origins}"),
    } + &joined(&modules.connect)
        + &crate::support::error_reporting::browser_origin(&laravel::config())
            .map(|origin| format!(" {origin}"))
            .unwrap_or_default();

    // Turnstile's check runs in an iframe from Cloudflare (its loader script is trusted by 'strict-dynamic').
    let mut frames = modules.frame;
    if turnstile::site_key().is_some() && !admin {
        frames.insert(0, turnstile::ORIGIN.to_owned());
    }
    let frame_src = match frames.is_empty() {
        true => String::new(),
        false => format!("frame-src{}; ", joined(&frames)),
    };

    // Violations go to the endpoint a module takes them at (csp_reports), on this service:
    // `report-to` for current browsers (through the Reporting-Endpoints header) and `report-uri` for
    // those that only know the old directive.
    let reports = crate::modules::csp_reports(&laravel::config())
        .map(|path| format!("{}{path}", app.url.to_string().trim_end_matches('/')));
    let report = reports
        .as_ref()
        .map(|url| format!("; report-uri {url}; report-to csp"))
        .unwrap_or_default();
    let mut response = response.with_header(
        "content-security-policy",
        format!(
            "default-src 'self'; script-src 'nonce-{nonce}' 'strict-dynamic'; style-src {style_src}; \
             img-src {img_src}; font-src {font_src}; connect-src {connect_src}; {frame_src}worker-src 'self'; object-src 'none'; \
             base-uri 'self'; form-action 'self'; frame-ancestors 'none'{report}"
        ),
    );
    if let Some(url) = reports {
        response = response.with_header("reporting-endpoints", format!("csp=\"{url}\""));
    }

    if app.url.to_string().starts_with("https://") {
        return response.with_header("strict-transport-security", "max-age=31536000; includeSubDomains");
    }

    response
}

#[cfg(test)]
mod tests {
    use super::local_path;

    #[test]
    fn only_local_paths_are_kept_for_after_confirming() {
        assert_eq!(local_path("https://cms.test/admin/users?page=2"), "/admin/users?page=2");
        assert_eq!(local_path("https://cms.test"), "/");
        assert_eq!(local_path("/settings"), "/settings");
        assert_eq!(local_path("//evil.test/x"), "/");
        assert_eq!(local_path("/\\evil.test"), "/");
        assert_eq!(local_path("javascript:alert(1)"), "/");
    }
}

/// Sends visitors on an old address of imported content (`/?p=12`, `/2020/01/hello-world/`) to
/// the page it became. Looked up only for those query strings and for addresses that would 404.
#[middleware]
pub async fn imported_redirects(request: Request, next: Next) -> laravel::Result<Response> {
    if request.method() != laravel::http::Method::GET || AppRole::current().is_admin_path(request.path()) {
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
        && let Some(target) = crate::support::importing::redirect_for(&old).await?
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
        if let Some(target) = crate::support::importing::redirect_for(&candidate).await? {
            return Ok(Redirect::to(target).permanent().into_response());
        }
    }

    Ok(response)
}
