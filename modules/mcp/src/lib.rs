//! Lets AI assistants (MCP clients) work with the CMS as the person who connected
//! them: an MCP server at `/api/mcp` that runs the kernel's and modules' tools (`cms_kernel::tools`)
//! with that person's permissions. Apps sign in through the oauth module, which asks this one what
//! they may do (`OauthHooks`); clients without OAuth use a personal token from Settings → AI
//! assistants (`handlers::connections`). See docs/features/mcp.md.
//! Off with `MCP_ENABLED=false`, removed with `npm run module:remove mcp`.

pub mod handlers;
pub mod scopes;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{forbid_while_impersonating, require_password, require_verified_email};
use cms_kernel::modules::{Extensions, Module};
use cms_kernel::support::i18n::Bundle;
use cms_module_oauth::hooks::OauthHooks;

use crate::handlers::{connections, endpoint_metadata, messages, resource_metadata};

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

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn OauthHooks>(self);
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/.well-known/oauth-protected-resource", resource_metadata::show);
            route.get("/.well-known/oauth-protected-resource/api/mcp", endpoint_metadata::show);

            // Like the kernel's account pages, not while staff view the site as this customer.
            route
                .middleware((Authenticate, forbid_while_impersonating, require_verified_email))
                .group(|route| {
                    route.get("/settings/ai-assistants", connections::index);
                    // A token outlives the session: confirm the password first.
                    route
                        .post("/settings/ai-assistants", connections::store)
                        .middleware((require_password, Throttle::per_minute(6).bucket("mcp-tokens")));
                    route.delete("/settings/ai-assistants/{oauth_connection}", connections::destroy);
                });
        }
    }

    /// The MCP server. The limit is per address and generous, as hosted assistants call from
    /// shared addresses; each connection has its own as well (`handlers::messages`).
    fn api_routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route
                .middleware(Throttle::per_minute(600).bucket("mcp"))
                .group(|route| {
                    route.post("/mcp", messages::store);
                    route.get("/mcp", messages::index);
                    route.delete("/mcp", messages::destroy);
                });
        }
    }

    /// Tells Settings (resources/js/site/settings-nav.ts) whether to list AI assistants.
    fn props(&self, bundle: Bundle) -> Option<Value> {
        match bundle {
            Bundle::Site => Some(json!({ "enabled": enabled() })),
            Bundle::Admin => None,
        }
    }
}
