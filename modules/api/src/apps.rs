//! Apps that use the API as the people who connect them: staff register them (Admin → Settings →
//! API), people approve them on the oauth module's consent screen, and their access tokens work
//! here for the scopes the person granted, of those staff still let the app ask for.

use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::models::User;
use cms_kernel::support::sites;
use cms_module_oauth::hooks::{Consent, ConsentFuture, ConsentScope, OauthHooks};
use cms_module_oauth::models::{OauthClient, OauthConnection};
use cms_module_oauth::tokens::{self, Kind};

use crate::Api;
use crate::scopes;
use crate::settings::ApiSettings;

/// Where the API is, as tokens name it (RFC 8707).
pub const RESOURCE: &str = "/api/v1";

impl OauthHooks for Api {
    fn oauth_resource(&self) -> &'static str {
        RESOURCE
    }

    fn oauth_scopes(&self) -> Vec<&'static str> {
        scopes::all(&laravel::config()).iter().map(|scope| scope.key).collect()
    }

    /// Only apps staff registered here, for what they let it ask for and the person may put on a
    /// token of their own. Reading comes with the connection; writing only when ticked.
    fn oauth_consent<'a>(&'a self, client: &'a OauthClient, user: &'a User, asked: &'a [String]) -> ConsentFuture<'a> {
        Box::pin(async move {
            if !client.is_registered() {
                return Ok(Err("Only apps this site's staff registered can use the API."));
            }
            let allowed = client.allowed_scopes();
            let wanted: Vec<&str> = match asked {
                [] => allowed,
                asked => asked
                    .iter()
                    .map(String::as_str)
                    .filter(|scope| allowed.contains(scope))
                    .collect(),
            };
            let settings = ApiSettings::of_site().await?;
            let scopes: Vec<ConsentScope> = scopes::offered_to(user, &settings)
                .await?
                .into_iter()
                .filter(|offered| wanted.contains(&offered.key))
                .map(|offered| ConsentScope {
                    key: offered.key,
                    title: offered.title,
                    optional: offered.writes,
                })
                .collect();
            if scopes.is_empty() {
                return Ok(Err("You can't give this app anything it asks for on this site."));
            }
            Ok(Ok(Consent {
                scopes,
                disconnect_at: "You can disconnect it any time under Settings → API tokens.",
            }))
        })
    }
}

/// Who an app's access token acts for, and what it may do: the scopes its connection holds that
/// the app may still ask for and the API still knows. `None` when the token doesn't work here.
pub struct AppAccess {
    pub user: User,
    pub connection: OauthConnection,
    pub client: OauthClient,
    pub abilities: Vec<String>,
}

pub fn is_app_token(token: &str) -> bool {
    token.starts_with(Kind::Access.prefix())
}

pub async fn authenticate(token: &str) -> laravel::Result<Option<AppAccess>> {
    let Some(access) = tokens::authenticate(token).await? else {
        return Ok(None);
    };
    let Some(client_id) = access.connection.oauth_client_id else {
        return Ok(None);
    };
    let Some(client) = OauthClient::find(client_id).await? else {
        return Ok(None);
    };
    if client.site_id != Some(sites::current_id()) {
        return Ok(None);
    }
    let known = scopes::all(&laravel::config());
    let allowed = client.allowed_scopes();
    let abilities: Vec<String> = access
        .connection
        .scopes
        .split_whitespace()
        .filter(|scope| allowed.contains(scope) && known.iter().any(|known| known.key == *scope))
        .map(str::to_owned)
        .collect();
    if abilities.is_empty() {
        return Ok(None);
    }
    Ok(Some(AppAccess {
        user: access.user,
        connection: access.connection,
        client,
        abilities,
    }))
}

/// Whether `connection` is to the API: it holds one of the API's scopes. A registered app's
/// connection to another server (MCP) isn't.
pub fn is_api_connection(connection: &OauthConnection, known: &[scopes::Scope]) -> bool {
    known.iter().any(|scope| connection.holds(scope.key))
}

/// RFC 9728: where the API's tokens come from, for apps that find out from a `401`.
pub async fn resource_metadata(request: Request) -> laravel::Result<Json<Value>> {
    let keys: Vec<&str> = scopes::all(&laravel::config()).iter().map(|scope| scope.key).collect();
    Ok(Json(json!({
        "resource": format!("{}{RESOURCE}", request.origin()),
        "authorization_servers": [request.origin()],
        "scopes_supported": keys,
        "bearer_methods_supported": ["header"],
        "resource_name": cms_kernel::support::settings::current().await?.site_name,
    })))
}
