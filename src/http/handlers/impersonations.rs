//! Support staff viewing the site as a customer. The admin and site are separate services with
//! separate sessions, so the admin service issues a single-use token (valid 60 seconds, stored hashed
//! in the shared cache) and the site exchanges it for a session marked as impersonated.
//!
//! Guard rails: needs `users.impersonate` and a fresh password confirmation; staff, suspended users
//! and yourself can't be impersonated; account security pages are off-limits while impersonating;
//! it ends by itself after `IMPERSONATION_MINUTES` (60); and every start and stop is in the audit log.

use laravel::auth::Auth;
use laravel::cache;
use laravel::config::Section;
use laravel::http::{Next, middleware};
use laravel::inertia::{self, HttpResponse};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::config::cms::Cms;
use crate::http::handlers::dashboard;
use crate::models::{User, UserPolicy};
use crate::support::audit::Entry;
use crate::support::fingerprint;

/// Session key holding who started the impersonation: `{ id, name }`.
pub const IMPERSONATOR: &str = "impersonator";

#[derive(Serialize, Deserialize)]
struct Ticket {
    admin_id: u64,
    admin_name: String,
    user_id: u64,
}

#[derive(Serialize, Deserialize)]
struct Impersonator {
    id: u64,
    name: String,
    /// Sessions from before the time limit have none, and end at once.
    #[serde(default)]
    started_at: Option<Timestamp>,
}

/// Admin service: issue a one-time link and send the admin to the site with it.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    cms: Section<Cms>,
    user: User,
) -> laravel::Result<HttpResponse> {
    admin.authorize(UserPolicy::impersonate, &user).await?;

    let token = laravel::str::random(48);
    let ticket = Ticket {
        admin_id: admin.id,
        admin_name: admin.name.clone(),
        user_id: user.id,
    };

    cache::put(&ticket_key(&token), serde_json::to_string(&ticket)?, 60.seconds()).await?;

    Entry::new("impersonation.issued", format!("Opened the site as {}", user.email))
        .by(admin.id)
        .on("user", user.id)
        .record()
        .await;

    let site = cms.site_url.clone().unwrap_or_default();

    inertia::location(format!("{site}/impersonate/{token}"))
}

/// Site service: exchange the token for a session as the user.
pub async fn show(auth: Auth<User>, session: Session, Params(token): Params<String>) -> laravel::Result<Redirect> {
    let ticket: Option<String> = cache::pull(&ticket_key(&token)).await?;
    let Some(ticket) = ticket.and_then(|json| serde_json::from_str::<Ticket>(&json).ok()) else {
        laravel::abort!(404);
    };

    let (Some(admin), Some(user)) = (User::find(ticket.admin_id).await?, User::find(ticket.user_id).await?) else {
        laravel::abort!(404);
    };

    laravel::abort_unless(admin.can(UserPolicy::impersonate, &user).await?, 403)?;

    // Not `logout`: that would also sign whoever was here out of every other device.
    session.invalidate()?;

    auth.login(&user).await?;
    session.put(
        IMPERSONATOR,
        Impersonator {
            id: admin.id,
            name: ticket.admin_name,
            started_at: Some(laravel::now().timestamp()),
        },
    );

    Entry::new(
        "impersonation.started",
        format!("Started viewing the site as {}", user.email),
    )
    .by(admin.id)
    .on("user", user.id)
    .record()
    .await;

    Ok(redirect!(dashboard::show))
}

/// Site service: end the impersonation and sign out. Only an impersonated session gets here: anyone
/// else would learn where the admin panel lives.
pub async fn destroy(auth: Auth<User>, session: Session, cms: Section<Cms>) -> laravel::Result<HttpResponse> {
    laravel::abort_unless(stop(&auth, &session).await?, 404)?;

    let admin = cms.admin_url.clone().unwrap_or_default();

    inertia::location(format!("{admin}/admin/users"))
}

/// Ends an impersonation, if this session is one, and says whether it was. Signing out while
/// viewing the site as a customer comes here too.
pub async fn stop(auth: &Auth<User>, session: &Session) -> laravel::Result<bool> {
    let Some(impersonator) = session.get::<Impersonator>(IMPERSONATOR) else {
        return Ok(false);
    };

    if let Some(user) = auth.user().await? {
        Entry::new(
            "impersonation.stopped",
            format!("Stopped viewing the site as {}", user.email),
        )
        .by(impersonator.id)
        .on("user", user.id)
        .record()
        .await;
    }
    end(session)?;

    Ok(true)
}

/// Signs the impersonated session out. Not `logout`, which would give the customer a new remember
/// token and so sign them out on all their own devices.
pub fn end(session: &Session) -> laravel::Result<()> {
    session.forget(IMPERSONATOR);
    session.invalidate()
}

/// Account security pages (password, 2FA, sessions, API tokens, profile) aren't available while
/// impersonating, so support staff can't lock a customer out of their own account...
#[middleware]
pub async fn forbid_while_impersonating(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    laravel::abort_if(session.has(IMPERSONATOR), 403)?;

    Ok(next.run(request).await)
}

/// Whether a session impersonating `user` may continue: within its time limit, and the admin who
/// started it must still exist and still be allowed to impersonate them. Checked on every request,
/// so suspending or demoting the admin ends their impersonation right away.
pub async fn still_allowed(session: &Session, user: &User) -> laravel::Result<bool> {
    let Some(impersonator) = session.get::<Impersonator>(IMPERSONATOR) else {
        return Ok(true);
    };

    let minutes = laravel::config().section::<Cms>().impersonation_minutes;
    let cutoff = laravel::now().minus(minutes.minutes()).timestamp();
    if impersonator.started_at.is_none_or(|started| started < cutoff) {
        return Ok(false);
    }

    match User::find(impersonator.id).await? {
        Some(admin) => admin.can(UserPolicy::impersonate, user).await,
        None => Ok(false),
    }
}

fn ticket_key(token: &str) -> String {
    format!("impersonation:{}", fingerprint::sha256(token))
}
