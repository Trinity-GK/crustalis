//! The OAuth 2.1 server apps sign people in with: AI assistants for the mcp module's server, and
//! the API's apps. Apps register themselves (`handlers::clients`), people approve them on the
//! consent screen (`handlers::authorizations`), and each server that takes the tokens says what it
//! offers through `hooks::OauthHooks`. `oauth:prune` clears expired tokens. No switch: the modules
//! that need it require it. See docs/features/oauth.md.

pub mod flow;
pub mod handlers;
pub mod hooks;
pub mod models;
pub mod tokens;

use laravel::auth::Authenticate;
use laravel::config::Config;
use laravel::console::{Console, command};
use laravel::event::{Event, listener};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::{Value, json};

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::events::SignedOutElsewhere;
use cms_kernel::http::middleware::{forbid_while_impersonating, require_password, require_verified_email};
use cms_kernel::models::User;
use cms_kernel::modules::{AccountHooks, Extensions, Module, SectionFuture, Task};

use crate::handlers::{access_tokens, authorizations, clients, revocations, server_metadata};
use crate::models::OauthConnection;

pub static MODULE: Oauth = Oauth;

pub struct Oauth;

impl Module for Oauth {
    fn name(&self) -> &'static str {
        "oauth"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
    }

    /// When each connection was last used.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["oauth_connections"]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() && hooks::served() {
            route.get("/.well-known/oauth-authorization-server", server_metadata::show);

            // Like the kernel's account pages, not while staff view the site as this customer.
            // Approving gives out a token that outlives the session: confirm the password first.
            route
                .middleware((Authenticate, forbid_while_impersonating, require_verified_email))
                .group(|route| {
                    route
                        .get("/oauth/authorize", authorizations::show)
                        .middleware(require_password);
                    route
                        .post("/oauth/authorize", authorizations::store)
                        .middleware((require_password, Throttle::per_minute(10).bucket("oauth-consent")));
                });
        }
    }

    /// The endpoints apps call without cookies, while a module takes the tokens (`hooks::served`). The limits are per address and generous, as
    /// hosted apps call from shared addresses: they stop floods and guessing (each bad token costs
    /// a hash and a lookup).
    fn api_routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() && hooks::served() {
            route
                .post("/oauth/register", clients::store)
                .middleware(Throttle::per_hour(60).bucket("oauth-register"));
            route
                .post("/oauth/token", access_tokens::store)
                .middleware(Throttle::per_minute(120).bucket("oauth-token"));
            route
                .post("/oauth/revoke", revocations::store)
                .middleware(Throttle::per_minute(60).bucket("oauth-revoke"));
        }
    }
}

impl AccountHooks for Oauth {
    /// Their connections' names, scopes and dates; never the token hashes.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let connections: Vec<Value> = OauthConnection::query()
                .filter(OauthConnection::user_id.eq(user.id))
                .get()
                .await?
                .into_iter()
                .map(|connection| {
                    json!({
                        "name": connection.name,
                        "scopes": connection.scopes,
                        "last_used_at": connection.last_used_at,
                        "expires_at": connection.expires_at,
                        "created_at": connection.created_at,
                    })
                })
                .collect();
            Ok((!connections.is_empty()).then(|| json!(connections)))
        })
    }

    /// An account that goes takes every app it let in with it.
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            tokens::revoke_all(user.id).await?;
            Ok(())
        })
    }
}

/// A new password, signing out other devices or turning on two-factor ends every app's access, as
/// it does the browsers'.
#[listener]
pub async fn revoke_connections_on_sign_out(event: Event<SignedOutElsewhere>) {
    if let Err(error) = tokens::revoke_all(event.user_id).await {
        laravel::report(error);
    }
}

/// Deletes expired tokens and connections, and apps nobody connected (scheduled with the kernel's
/// `cms:prune`, at `SCHEDULE_PRUNE`).
#[command("oauth:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let (tokens, connections, clients) = tokens::prune().await?;

    console.info(format!(
        "Deleted {tokens} token(s), {connections} connection(s) and {clients} app(s)."
    ));

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let times = config.section::<ScheduleConfig>();
    if let Some(expression) = ScheduleConfig::when(&times.prune) {
        schedule
            .command("oauth:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
