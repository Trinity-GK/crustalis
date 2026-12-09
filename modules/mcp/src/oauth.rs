//! OAuth 2.1 for AI apps, as the MCP authorization spec asks: discovery documents (RFC 9728,
//! RFC 8414), dynamic client registration (RFC 7591), a consent screen, the authorization-code
//! grant with PKCE (S256 only), refresh tokens that work once (a reused one ends the connection),
//! and revocation (RFC 7009). Apps are public clients: they have no secret, so the exact redirect
//! address and the PKCE verifier are what tie a sign-in to the app that asked.

use std::collections::HashMap;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::cache;
use laravel::inertia::{self, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::models::{McpClient, McpConnection};
use crate::tokens::{self, ACCESS_MINUTES, Kind, SCOPES};
use cms_kernel::models::{Permission, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::fingerprint;

const CODE_MINUTES: i64 = 10;
const MAX_REDIRECTS: usize = 5;

/// `https://host[:port]` as the client reached this site (behind trusted proxies, as it sent it).
pub fn origin(request: &Request) -> String {
    request.origin()
}

/// The MCP server's address, which tokens are for.
fn resource(request: &Request) -> String {
    format!("{}/api/mcp", origin(request))
}

/// RFC 9728: where the MCP server's tokens come from.
pub async fn protected_resource(request: Request) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({
        "resource": resource(&request),
        "authorization_servers": [origin(&request)],
        "scopes_supported": SCOPES,
        "bearer_methods_supported": ["header"],
        "resource_name": cms_kernel::support::settings::current().await?.site_name,
    })))
}

/// RFC 8414: how to sign in.
pub async fn metadata(request: Request) -> Json<Value> {
    let base = origin(&request);
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/oauth/authorize"),
        "token_endpoint": format!("{base}/api/oauth/token"),
        "registration_endpoint": format!("{base}/api/oauth/register"),
        "revocation_endpoint": format!("{base}/api/oauth/revoke"),
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "revocation_endpoint_auth_methods_supported": ["none"],
        "scopes_supported": SCOPES,
    }))
}

// --- Registration ---------------------------------------------------------------------------------

#[derive(Deserialize)]
struct Registration {
    #[serde(default)]
    redirect_uris: Vec<String>,
    client_name: Option<String>,
    token_endpoint_auth_method: Option<String>,
}

/// RFC 7591: an app registers its name and redirect addresses and gets a client id.
pub async fn register(request: Request) -> laravel::Result<Response> {
    let body = request.content().map(|bytes| bytes.as_ref()).unwrap_or_default();
    let Ok(registration) = serde_json::from_slice::<Registration>(body) else {
        return Ok(registration_error(
            "The registration must be a JSON object with redirect_uris.",
        ));
    };
    if registration
        .token_endpoint_auth_method
        .as_deref()
        .is_some_and(|method| method != "none")
    {
        return Ok(registration_error(
            "Only public clients (token_endpoint_auth_method \"none\") can register.",
        ));
    }
    if registration.redirect_uris.is_empty() || registration.redirect_uris.len() > MAX_REDIRECTS {
        return Ok(redirect_error(&format!(
            "Give between 1 and {MAX_REDIRECTS} redirect_uris."
        )));
    }
    if let Some(bad) = registration.redirect_uris.iter().find(|uri| !acceptable_redirect(uri)) {
        return Ok(redirect_error(&format!(
            "{bad} can't be a redirect address: use https, http on localhost, or an app's own scheme, without a fragment."
        )));
    }

    let name: String = registration
        .client_name
        .unwrap_or_default()
        .chars()
        .filter(|character| !character.is_control())
        .take(100)
        .collect::<String>()
        .trim()
        .to_owned();
    let name = if name.is_empty() {
        "AI assistant".to_owned()
    } else {
        name
    };

    let client = create!(McpClient {
        client_id: laravel::str::random(32),
        name: &name,
        redirect_uris: serde_json::to_string(&registration.redirect_uris)?,
    })
    .await?;

    Ok(Json(json!({
        "client_id": client.client_id,
        "client_id_issued_at": client.created_at.as_second(),
        "client_name": client.name,
        "redirect_uris": client.redirects(),
        "token_endpoint_auth_method": "none",
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
    }))
    .with_status(201))
}

/// `https` anywhere, `http` only back to this computer (a desktop app listening on localhost), or
/// an app's own scheme (RFC 8252, such as `cursor://…`). Never a fragment, `javascript:` and such.
pub fn acceptable_redirect(uri: &str) -> bool {
    let Ok(url) = url::Url::parse(uri) else {
        return false;
    };
    if url.fragment().is_some() || uri.len() > 2000 {
        return false;
    }
    match url.scheme() {
        "https" => url.host_str().is_some(),
        "http" => matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")),
        "javascript" | "data" | "file" | "blob" | "vbscript" | "about" | "ftp" | "ws" | "wss" => false,
        _ => true,
    }
}

fn registration_error(description: &str) -> Response {
    Json(json!({ "error": "invalid_client_metadata", "error_description": description })).with_status(400)
}

fn redirect_error(description: &str) -> Response {
    Json(json!({ "error": "invalid_redirect_uri", "error_description": description })).with_status(400)
}

// --- Consent --------------------------------------------------------------------------------------

/// What the app sends to `/oauth/authorize`, and the consent form sends back.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Authorization {
    #[serde(default)]
    response_type: String,
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    redirect_uri: String,
    #[serde(default)]
    code_challenge: String,
    #[serde(default)]
    code_challenge_method: String,
    state: Option<String>,
    scope: Option<String>,
    resource: Option<String>,
}

/// A request that can't be answered at the app's address: shown on the page, never redirected.
enum Refusal {
    Page(&'static str),
    Redirect(String),
}

impl Authorization {
    async fn check(&self, request: &Request) -> laravel::Result<Result<McpClient, Refusal>> {
        let Some(client) = McpClient::first_where(McpClient::client_id.eq(self.client_id.as_str())).await? else {
            return Ok(Err(Refusal::Page(
                "This app isn't registered here. Start connecting again from the app.",
            )));
        };
        if !client.allows_redirect(&self.redirect_uri) {
            return Ok(Err(Refusal::Page(
                "This sign-in would return to an address the app didn't register.",
            )));
        }
        if self.response_type != "code" {
            return Ok(Err(Refusal::Redirect(self.back("unsupported_response_type", request))));
        }
        if self.code_challenge.len() < 43 || self.code_challenge_method != "S256" {
            return Ok(Err(Refusal::Redirect(self.back("invalid_request", request))));
        }
        if self
            .resource
            .as_deref()
            .is_some_and(|asked| asked.trim_end_matches('/') != resource(request))
        {
            return Ok(Err(Refusal::Redirect(self.back("invalid_target", request))));
        }
        Ok(Ok(client))
    }

    fn scopes(&self) -> String {
        tokens::normalize(self.scope.as_deref().unwrap_or(tokens::READ))
    }

    /// The app's address with `query` added (and the state and issuer, RFC 9207).
    fn redirect(&self, mut query: Vec<(&str, String)>, request: &Request) -> String {
        if let Some(state) = &self.state {
            query.push(("state", state.clone()));
        }
        query.push(("iss", origin(request)));
        let mut url = url::Url::parse(&self.redirect_uri).expect("checked when the app registered");
        url.query_pairs_mut().extend_pairs(query);
        url.to_string()
    }

    fn back(&self, error: &str, request: &Request) -> String {
        self.redirect(vec![("error", error.to_owned())], request)
    }
}

/// The consent screen: who's asking, for what, and where it goes back to.
pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let query = request.uri().query().unwrap_or_default();
    let pairs: HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
    let asked: Authorization = serde_json::from_value(json!(pairs))?;
    if user.owes_two_factor().await? {
        return Ok(Redirect::to("/settings/two-factor")
            .with(
                "status",
                "Set up two-factor authentication before you connect an AI assistant.",
            )
            .into_response());
    }

    let client = match asked.check(&request).await? {
        Ok(client) => client,
        Err(Refusal::Redirect(url)) => return Ok(Redirect::to(url).into_response()),
        Err(Refusal::Page(problem)) => return Ok(refused(problem, None).into_response()),
    };
    if !user.can_do(Permission::AdminAccess).await? {
        let cancel = asked.back("access_denied", &request);
        return Ok(refused("Only staff can connect AI assistants to the CMS.", Some(cancel)).into_response());
    }

    let returns_to = url::Url::parse(&asked.redirect_uri)
        .ok()
        .map(|url| match url.host_str() {
            Some(host) => host.to_owned(),
            None => url.scheme().to_owned(),
        })
        .unwrap_or_default();

    Ok(inertia::render(
        "mcp/Authorize",
        props! {
            "app" => client.name,
            "returnsTo" => returns_to,
            "wantsWrite" => asked.scopes().contains(tokens::WRITE),
            "request" => asked,
            "problem" => Value::Null,
            "cancel" => Value::Null,
        },
    )
    .into_response())
}

fn refused(problem: &str, cancel: Option<String>) -> inertia::Page {
    inertia::render(
        "mcp/Authorize",
        props! { "problem" => cms_kernel::support::i18n::trans(problem), "cancel" => cancel },
    )
}

#[derive(Deserialize)]
pub struct Decision {
    #[serde(flatten)]
    request: Authorization,
    #[serde(default)]
    approve: bool,
    /// Whether the person lets the app make changes, when it asked to.
    #[serde(default)]
    write: bool,
}

/// What the code stands for, kept in the cache until the app trades it for tokens.
#[derive(Serialize, Deserialize)]
struct Code {
    user_id: u64,
    client: u64,
    redirect_uri: String,
    challenge: String,
    scopes: String,
}

fn code_key(code: &str) -> String {
    format!("mcp-code:{}", fingerprint::sha256(code))
}

/// The person's answer: back to the app with a one-time code, or with `access_denied`.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let decision: Decision = serde_json::from_slice(request.content().map(|bytes| bytes.as_ref()).unwrap_or_default())
        .map_err(|_| laravel::abort(400))?;
    let asked = &decision.request;

    let client = match asked.check(&request).await? {
        Ok(client) => client,
        Err(Refusal::Redirect(url)) => return go(url),
        Err(Refusal::Page(_)) => return Err(laravel::abort(400)),
    };
    if !decision.approve || !user.can_do(Permission::AdminAccess).await? || user.owes_two_factor().await? {
        return go(asked.back("access_denied", &request));
    }

    let scopes = match decision.write && asked.scopes().contains(tokens::WRITE) {
        true => tokens::normalize(tokens::WRITE),
        false => tokens::normalize(tokens::READ),
    };
    let code = laravel::str::random(48);
    let stored = Code {
        user_id: user.id,
        client: client.id,
        redirect_uri: asked.redirect_uri.clone(),
        challenge: asked.code_challenge.clone(),
        scopes,
    };
    cache::put(
        &code_key(&code),
        serde_json::to_string(&stored)?,
        CODE_MINUTES.minutes(),
    )
    .await?;

    go(asked.redirect(vec![("code", code)], &request))
}

// --- Tokens ---------------------------------------------------------------------------------------

/// The token endpoint's form (or JSON) fields.
fn fields(request: &Request) -> HashMap<String, String> {
    let body = request.content().map(|bytes| bytes.as_ref()).unwrap_or_default();
    match serde_json::from_slice::<HashMap<String, Value>>(body) {
        Ok(json) => json
            .into_iter()
            .filter_map(|(key, value)| value.as_str().map(|value| (key, value.to_owned())))
            .collect(),
        Err(_) => url::form_urlencoded::parse(body).into_owned().collect(),
    }
}

fn grant_error(error: &str, description: &str) -> Response {
    Json(json!({ "error": error, "error_description": description }))
        .with_status(400)
        .with_header("cache-control", "no-store")
}

/// Trades a code (with its PKCE verifier) or a refresh token for new tokens.
pub async fn token(request: Request) -> laravel::Result<Response> {
    let fields = fields(&request);
    let get = |key: &str| fields.get(key).map(String::as_str).unwrap_or_default();

    match get("grant_type") {
        "authorization_code" => {
            exchange_code(
                &request,
                get("code"),
                get("redirect_uri"),
                get("client_id"),
                get("code_verifier"),
                fields.get("resource"),
            )
            .await
        }
        "refresh_token" => refresh(get("refresh_token"), get("client_id")).await,
        _ => Ok(grant_error(
            "unsupported_grant_type",
            "Use authorization_code or refresh_token.",
        )),
    }
}

async fn exchange_code(
    request: &Request,
    code: &str,
    redirect_uri: &str,
    client_id: &str,
    verifier: &str,
    asked_resource: Option<&String>,
) -> laravel::Result<Response> {
    let Some(stored) = cache::pull::<String>(&code_key(code)).await? else {
        return Ok(grant_error("invalid_grant", "The code is unknown, used or expired."));
    };
    let stored: Code = serde_json::from_str(&stored)?;
    let Some(mut client) = McpClient::first_where(McpClient::client_id.eq(client_id)).await? else {
        return Ok(grant_error("invalid_grant", "The code was issued to another app."));
    };
    if client.id != stored.client || stored.redirect_uri != redirect_uri {
        return Ok(grant_error(
            "invalid_grant",
            "The code was issued to another app or address.",
        ));
    }
    if !(43..=128).contains(&verifier.len()) || !challenge_matches(verifier, &stored.challenge) {
        return Ok(grant_error("invalid_grant", "The code verifier doesn't match."));
    }
    if asked_resource.is_some_and(|asked| asked.trim_end_matches('/') != resource(request)) {
        return Ok(grant_error(
            "invalid_target",
            "Tokens here are only for this site's MCP server.",
        ));
    }
    let Some(user) = User::find(stored.user_id).await?.filter(|user| !user.is_suspended()) else {
        return Ok(grant_error("invalid_grant", "The account can't be used."));
    };

    let connection = match McpConnection::first_where(
        McpConnection::user_id.eq(user.id) & McpConnection::mcp_client_id.eq(client.id),
    )
    .await?
    {
        Some(mut connection) => {
            update!(connection {
                scopes: &stored.scopes,
                name: &client.name
            })
            .await?;
            connection
        }
        None => {
            create!(McpConnection {
                user_id: user.id,
                mcp_client_id: client.id,
                name: &client.name,
                scopes: &stored.scopes,
            })
            .await?
        }
    };
    update!(client {
        last_used_at: laravel::now()
    })
    .await?;

    Entry::new("mcp.connected", format!("Connected the AI assistant “{}”", client.name))
        .by(user.id)
        .with(json!({ "scopes": connection.scopes }))
        .record()
        .await;

    issued(&connection).await
}

/// S256: the verifier's SHA-256, base64url without padding, is the challenge.
fn challenge_matches(verifier: &str, challenge: &str) -> bool {
    let computed = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    constant_time_eq::constant_time_eq(computed.as_bytes(), challenge.as_bytes())
}

async fn refresh(token: &str, client_id: &str) -> laravel::Result<Response> {
    let Some(mut record) = tokens::find(token, &[Kind::Refresh]).await? else {
        return Ok(grant_error("invalid_grant", "The refresh token is unknown."));
    };
    let Some(connection) = McpConnection::find(record.mcp_connection_id).await? else {
        return Ok(grant_error("invalid_grant", "The connection was revoked."));
    };
    let client = match connection.mcp_client_id {
        Some(id) => McpClient::find(id).await?,
        None => None,
    };
    if client.is_none_or(|client| client.client_id != client_id) {
        return Ok(grant_error(
            "invalid_grant",
            "The refresh token belongs to another app.",
        ));
    }
    // A refresh token works once. Seeing it again means it was copied: end the connection.
    if record.used_at.is_some() {
        Entry::new(
            "mcp.token_reused",
            format!("Disconnected “{}”: a refresh token was used twice", connection.name),
        )
        .by(connection.user_id)
        .record()
        .await;
        connection.delete().await?;
        return Ok(grant_error("invalid_grant", "The refresh token was already used."));
    }
    if record.is_expired() || connection.is_expired() {
        return Ok(grant_error("invalid_grant", "The refresh token expired."));
    }
    if User::find(connection.user_id)
        .await?
        .is_none_or(|user| user.is_suspended())
    {
        return Ok(grant_error("invalid_grant", "The account can't be used."));
    }

    update!(record {
        used_at: laravel::now()
    })
    .await?;
    issued(&connection).await
}

async fn issued(connection: &McpConnection) -> laravel::Result<Response> {
    let (access, refresh) = tokens::pair(connection).await?;
    Ok(Json(json!({
        "access_token": access,
        "token_type": "Bearer",
        "expires_in": ACCESS_MINUTES * 60,
        "refresh_token": refresh,
        "scope": connection.scopes,
    }))
    .with_header("cache-control", "no-store")
    .into_response())
}

/// RFC 7009: forgets a token. A refresh token takes its whole connection with it. Unknown tokens
/// get the same answer, so nothing is learned by trying.
pub async fn revoke(request: Request) -> laravel::Result<Response> {
    let fields = fields(&request);
    let token = fields.get("token").map(String::as_str).unwrap_or_default();

    if let Some(record) = tokens::find(token, &[Kind::Access, Kind::Refresh]).await? {
        match record.kind == Kind::Refresh.as_str() {
            true => {
                if let Some(connection) = McpConnection::find(record.mcp_connection_id).await? {
                    connection.delete().await?;
                }
            }
            false => {
                record.delete().await?;
            }
        }
    }
    Ok(().with_status(200))
}

/// Leaves the site for the app's address (which may be another scheme or this computer).
fn go(url: String) -> laravel::Result<Response> {
    Ok(inertia::location(url)?.into_response())
}
