//! Lets AI assistants (MCP clients) work with the CMS as the person who connected
//! them: an MCP server at `/api/mcp` that runs the kernel's and modules' tools (`cms_kernel::tools`)
//! with that person's permissions. Apps sign in with OAuth 2.1 (`oauth`); clients without it use a
//! personal token from Settings → AI assistants (`handlers::connections`). `mcp:prune` clears
//! expired tokens. See docs/ai-assistants.md.
//! Off with `MCP_ENABLED=false`, removed with `npm run module:remove mcp`.

pub mod handlers;
pub mod models;
pub mod oauth;
pub mod tokens;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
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
use cms_kernel::modules::{Module, SectionFuture, Task};
use cms_kernel::support::i18n::Bundle;

use crate::handlers::{
    access_tokens, authorizations, clients, connections, endpoint_metadata, messages, resource_metadata, revocations,
    server_metadata,
};
use crate::models::McpConnection;

pub static MODULE: Mcp = Mcp;

pub struct Mcp;

#[derive(Debug, Clone, Section)]
pub struct McpConfig {
    /// Whether the MCP server, its sign-in and Settings → AI assistants are served.
    #[env("MCP_ENABLED", default = true)]
    pub enabled: bool,
}

pub fn enabled() -> bool {
    laravel::config().section::<McpConfig>().enabled
}

impl Module for Mcp {
    fn name(&self) -> &'static str {
        "mcp"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<McpConfig>().enabled
    }

    /// When each assistant connection was last used.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["mcp_connections"]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/.well-known/oauth-protected-resource", resource_metadata::show);
            route.get("/.well-known/oauth-protected-resource/api/mcp", endpoint_metadata::show);
            route.get("/.well-known/oauth-authorization-server", server_metadata::show);

            // Like the kernel's account pages, not while staff view the site as this customer.
            route
                .middleware((Authenticate, forbid_while_impersonating, require_verified_email))
                .group(|route| {
                    // Approving gives out a token that outlives the session, like the tokens made
                    // below: confirm the password first.
                    route
                        .get("/oauth/authorize", authorizations::show)
                        .middleware(require_password);
                    route
                        .post("/oauth/authorize", authorizations::store)
                        .middleware((require_password, Throttle::per_minute(10).bucket("mcp-consent")));
                    route.get("/settings/ai-assistants", connections::index);
                    route
                        .post("/settings/ai-assistants", connections::store)
                        .middleware((require_password, Throttle::per_minute(6).bucket("mcp-tokens")));
                    route.delete("/settings/ai-assistants/{mcp_connection}", connections::destroy);
                });
        }
    }

    /// The MCP server and the OAuth endpoints apps call without cookies. The limits are per
    /// address and generous, as hosted assistants call from shared addresses: they stop floods
    /// and guessing (each bad token costs a hash and a lookup). The MCP server also limits each
    /// connection (`handlers::messages`).
    fn api_routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route
                .post("/oauth/register", clients::store)
                .middleware(Throttle::per_hour(60).bucket("mcp-register"));
            route
                .post("/oauth/token", access_tokens::store)
                .middleware(Throttle::per_minute(120).bucket("mcp-token"));
            route
                .post("/oauth/revoke", revocations::store)
                .middleware(Throttle::per_minute(60).bucket("mcp-revoke"));
            route
                .middleware(Throttle::per_minute(600).bucket("mcp"))
                .group(|route| {
                    route.post("/mcp", messages::store);
                    route.get("/mcp", messages::index);
                    route.delete("/mcp", messages::destroy);
                });
        }
    }

    /// Their connections' names, scopes and dates; never the token hashes.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let connections: Vec<Value> = McpConnection::query()
                .filter(McpConnection::user_id.eq(user.id))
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

    /// An account that goes takes every assistant it let in with it.
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            tokens::revoke_all(user.id).await?;
            Ok(())
        })
    }

    /// Tells Settings (resources/js/site/settings-nav.ts) whether to list AI assistants.
    fn props(&self, bundle: Bundle) -> Option<Value> {
        match bundle {
            Bundle::Site => Some(json!({ "enabled": enabled() })),
            Bundle::Admin => None,
        }
    }
}

/// A new password, signing out other devices or turning on two-factor ends every assistant's
/// access, as it does the browsers'.
#[listener]
pub async fn revoke_connections_on_sign_out(event: Event<SignedOutElsewhere>) {
    if let Err(error) = tokens::revoke_all(event.user_id).await {
        laravel::report(error);
    }
}

/// Deletes expired tokens and connections, and apps nobody connected (scheduled with the kernel's
/// `cms:prune`, at `SCHEDULE_PRUNE`).
#[command("mcp:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let (tokens, connections, clients) = tokens::prune().await?;

    console.info(format!(
        "Deleted {tokens} token(s), {connections} connection(s) and {clients} app(s)."
    ));

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    if !config.section::<McpConfig>().enabled {
        return;
    }
    let times = config.section::<ScheduleConfig>();
    if let Some(expression) = ScheduleConfig::when(&times.prune) {
        schedule
            .command("mcp:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
