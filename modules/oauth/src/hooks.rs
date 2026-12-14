//! What a server that takes this module's tokens tells it: where it is, its scopes, and what
//! someone may let an app do there. The mcp module's server is one; register yours in
//! `Module::extend` with `extensions.add::<dyn OauthHooks>(self)`.

use std::future::Future;
use std::pin::Pin;

use serde::Serialize;

use crate::models::OauthClient;
use cms_kernel::models::User;
use cms_kernel::modules::{Module, enabled, hooks};

/// A scope as the consent screen lists it.
#[derive(Debug, Clone, Serialize)]
pub struct ConsentScope {
    pub key: &'static str,
    /// What it lets the app do, in English; the consent screen translates it.
    pub title: &'static str,
    /// Left out unless the person ticks it, such as making changes. The others come with the
    /// connection.
    pub optional: bool,
}

/// What `user` may let an app do on a server.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Consent {
    pub scopes: Vec<ConsentScope>,
    /// Where they disconnect it later, a sentence in English, such as `You can disconnect it any
    /// time under Settings → AI assistants.`
    pub disconnect_at: &'static str,
}

pub type ConsentFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Result<Consent, &'static str>>> + Send + 'a>>;

pub trait OauthHooks: Sync {
    /// Its path from the site's root, such as `/api/mcp`. Tokens name it as their resource
    /// (RFC 8707), and a sign-in for it says so.
    fn oauth_resource(&self) -> &'static str;

    /// Every scope it knows, for the discovery documents.
    fn oauth_scopes(&self) -> Vec<&'static str>;

    /// The scope an app gets when it asks for none, for a server whose apps may not say what
    /// they want (MCP clients). Sign-ins that name no scope and no resource go to the first
    /// server with one.
    fn oauth_default_scope(&self) -> Option<&'static str> {
        None
    }

    /// What `user` may let `client` do here, of the scopes it `asked` for (the default scope
    /// when it asked for none): the scopes the consent screen lists, or why they can't connect
    /// it. A server can take only apps staff registered (`OauthClient::is_registered`), and only
    /// the scopes staff let them ask for (`OauthClient::allowed_scopes`).
    fn oauth_consent<'a>(&'a self, client: &'a OauthClient, user: &'a User, asked: &'a [String]) -> ConsentFuture<'a>;
}

/// The switched-on servers that take these tokens.
pub fn servers() -> Vec<&'static dyn OauthHooks> {
    let modules: Vec<&'static dyn Module> = enabled(&laravel::config());
    hooks::<dyn OauthHooks>(&modules)
        .into_iter()
        .map(|(_, server)| server)
        .collect()
}

/// Whether a switched-on module takes these tokens, while routes are registered: without one,
/// there's nothing to sign in to, and the module serves nothing.
pub fn served() -> bool {
    !hooks::<dyn OauthHooks>(&cms_kernel::modules::routing()).is_empty()
}

/// The server a sign-in is for: the one at `resource` (a path) when it names one, else the one
/// that knows the first scope asked for, else the first with a default scope.
pub fn server_for(resource: Option<&str>, asked: &[String]) -> Option<&'static dyn OauthHooks> {
    let servers = servers();
    if let Some(path) = resource {
        return servers.into_iter().find(|server| server.oauth_resource() == path);
    }
    let knows = |server: &&'static dyn OauthHooks| {
        asked
            .first()
            .is_some_and(|scope| server.oauth_scopes().contains(&scope.as_str()))
    };
    if let Some(server) = servers.iter().copied().find(knows) {
        return Some(server);
    }
    servers
        .into_iter()
        .find(|server| server.oauth_default_scope().is_some())
}
