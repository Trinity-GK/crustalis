//! "Sessions and devices": the signed-in user's active sessions, with sign-out for one or all others.
//!
//! Raw session IDs are credentials, so the browser only ever sees a SHA-256 of each one.

use laravel::auth::{Auth, RememberToken};
use laravel::db::{self, FromRow};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use cms_kernel::emit;
use cms_kernel::events::{OtherDeviceLogout, SessionRevoked};
use cms_kernel::models::User;
use cms_kernel::support::{fingerprint, request_info};
use ts_rs::TS;

#[derive(FromRow)]
struct SessionRow {
    id: String,
    ip_address: Option<String>,
    user_agent: Option<String>,
    last_activity: Timestamp,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[derive(TS)]
#[ts(export)]
struct BrowserSession {
    id: String,
    device: String,
    ip_address: Option<String>,
    #[ts(type = "string")]
    last_active: Timestamp,
    is_current: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SignOutOthers {
    #[validate(required, current_password)]
    current_password: Password,
}

pub async fn index(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let current = session.id();

    let rows: Vec<SessionRow> = db::table("sessions")
        .filter(db::col("user_id").eq(user.id))
        .order_by(db::col("last_activity").desc())
        .limit(50)
        .get()
        .await?;

    let sessions: Vec<BrowserSession> = rows
        .into_iter()
        .map(|row| BrowserSession {
            is_current: row.id == current,
            id: fingerprint::sha256(&row.id),
            device: request_info::describe_user_agent(row.user_agent.as_deref().unwrap_or_default()),
            ip_address: row.ip_address,
            last_active: row.last_activity,
        })
        .collect();

    Ok(inertia::render("settings/Sessions", props! { sessions }))
}

/// Signs one other device out. Its "remember me" cookie is invalidated too (by rotating the user's
/// remember token), so it can't sign itself straight back in; this device keeps its session...
pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    let current = session.id();

    let ids: Vec<String> = db::table("sessions")
        .filter(db::col("user_id").eq(user.id))
        .pluck::<String>("id")
        .await?;

    let Some(target) = ids
        .into_iter()
        .find(|sid| fingerprint::sha256(sid) == id && *sid != current)
    else {
        laravel::abort!(404);
    };

    db::table("sessions").filter(db::col("id").eq(&target)).delete().await?;
    update!(user {
        remember_token: None::<RememberToken>
    })
    .await?;

    emit!(SessionRevoked { user_id: user.id });

    Ok(Redirect::back().with("status", "That device has been signed out."))
}

/// Re-hashing the password changes its fingerprint, which signs out every other session and
/// "remember me" cookie (see the framework's `update_password`); the rows are then tidied away.
pub async fn destroy_others(
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<SignOutOthers>,
) -> laravel::Result<Redirect> {
    let Some(user) = auth.user().await? else {
        invalid!(current_password => "Please sign in again.");
    };

    auth.update_password(&form.current_password).await?;

    db::table("sessions")
        .filter(db::col("user_id").eq(user.id) & db::col("id").ne(session.id()))
        .delete()
        .await?;

    emit!(OtherDeviceLogout { user_id: user.id });
    emit!(cms_kernel::events::SignedOutElsewhere { user_id: user.id });

    Ok(Redirect::back().with("status", "You're signed out of all other devices."))
}
