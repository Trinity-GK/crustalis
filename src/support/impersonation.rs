//! Whether this session is support staff viewing the site as a customer, and ending it. The
//! accounts flow that starts one (`handlers::impersonations`) records who started it here; the
//! kernel reads it on every request: the shared props, the language switch, signing out and the
//! account check (`http::middleware`), which ends it once it's no longer allowed.

use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::config::cms::Cms;
use crate::models::{User, UserPolicy};
use crate::support::audit::Entry;

/// Session key holding who started the impersonation: `{ id, name }`.
pub const IMPERSONATOR: &str = "impersonator";

/// Who started an impersonation, kept in the session under [`IMPERSONATOR`].
#[derive(Serialize, Deserialize)]
pub struct Impersonator {
    pub id: u64,
    pub name: String,
    /// Sessions from before the time limit have none, and end at once.
    #[serde(default)]
    pub started_at: Option<Timestamp>,
}

/// Marks the session, just signed in as the customer, as `admin`'s impersonation from now on.
pub fn begin(session: &Session, admin: &User) {
    session.put(
        IMPERSONATOR,
        Impersonator {
            id: admin.id,
            name: admin.name.clone(),
            started_at: Some(laravel::now().timestamp()),
        },
    );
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
