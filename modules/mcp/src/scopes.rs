//! What an assistant may do on the MCP server: read, or read and make changes. The oauth module
//! asks this when someone approves an app (`OauthHooks`).

use cms_kernel::models::{Permission, User};
use cms_module_oauth::hooks::{Consent, ConsentFuture, ConsentScope, OauthHooks};
use cms_module_oauth::models::{OauthClient, OauthConnection};

use crate::Mcp;

pub const READ: &str = "mcp:read";
pub const WRITE: &str = "mcp:write";
pub const SCOPES: [&str; 2] = [READ, WRITE];

/// The scopes this server knows, in a fixed order; asking to write includes reading.
pub fn normalize(write: bool) -> String {
    match write {
        true => format!("{READ} {WRITE}"),
        false => READ.to_owned(),
    }
}

/// Whether `connection` may make changes, not only read.
pub fn can_write(connection: &OauthConnection) -> bool {
    connection.holds(WRITE)
}

impl OauthHooks for Mcp {
    fn oauth_resource(&self) -> &'static str {
        "/api/mcp"
    }

    fn oauth_scopes(&self) -> Vec<&'static str> {
        SCOPES.to_vec()
    }

    fn oauth_default_scope(&self) -> Option<&'static str> {
        Some(READ)
    }

    /// Staff only. Reading always comes with the connection; making changes only when the app asked
    /// and the person ticks it. An app staff registered gets only what they let it ask for, so one
    /// registered for the API can't borrow the trust that gives it here.
    fn oauth_consent<'a>(&'a self, client: &'a OauthClient, user: &'a User, asked: &'a [String]) -> ConsentFuture<'a> {
        Box::pin(async move {
            if !user.can_do(Permission::AdminAccess).await? {
                return Ok(Err("Only staff can connect AI assistants to the CMS."));
            }
            let allows = |scope: &str| !client.is_registered() || client.allowed_scopes().contains(&scope);
            if !allows(READ) {
                return Ok(Err("Staff haven't let this app connect as an AI assistant."));
            }
            let mut scopes = vec![ConsentScope {
                key: READ,
                title: "See what you can see in the admin: content, media, menus, settings and more.",
                optional: false,
            }];
            if allows(WRITE) && asked.iter().any(|scope| scope == WRITE) {
                scopes.push(ConsentScope {
                    key: WRITE,
                    title: "Make changes you could make, recorded in the audit log as yours.",
                    optional: true,
                });
            }
            Ok(Ok(Consent {
                scopes,
                disconnect_at: "You can disconnect it any time under Settings → AI assistants.",
            }))
        })
    }
}
