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
use laravel::inertia::{self, HttpResponse};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use cms_kernel::config::cms::Cms;
use cms_kernel::http::handlers::dashboard;
use cms_kernel::models::{User, UserPolicy};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::{fingerprint, impersonation, one_time};

const TICKET_SECONDS: i64 = 60;

#[derive(Serialize, Deserialize)]
struct Ticket {
    admin_id: u64,
    user_id: u64,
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
        user_id: user.id,
    };

    cache::put(
        &ticket_key(&token),
        serde_json::to_string(&ticket)?,
        TICKET_SECONDS.seconds(),
    )
    .await?;

    Entry::new("impersonation.issued", format!("Opened the site as {}", user.email))
        .by(admin.id)
        .on("user", user.id)
        .record()
        .await;

    let site = cms_kernel::support::sites::known_address(cms_kernel::support::sites::current_id())
        .unwrap_or_else(|| cms.site_url.clone().unwrap_or_default());

    inertia::location(format!("{site}/impersonate/{token}"))
}

/// Site service: exchange the token for a session as the user.
pub async fn show(auth: Auth<User>, session: Session, Params(token): Params<String>) -> laravel::Result<Redirect> {
    let ticket: Option<String> = one_time::take(&ticket_key(&token), TICKET_SECONDS).await?;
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
    impersonation::begin(&session, &admin);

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
    laravel::abort_unless(impersonation::stop(&auth, &session).await?, 404)?;

    let admin = cms.admin_url.clone().unwrap_or_default();

    inertia::location(format!("{admin}/admin/users"))
}

fn ticket_key(token: &str) -> String {
    format!("impersonation:{}", fingerprint::sha256(token))
}
