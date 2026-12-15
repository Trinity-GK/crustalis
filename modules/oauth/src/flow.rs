//! OAuth 2.1, as the MCP authorization spec asks: discovery (RFC 8414), dynamic client registration
//! (RFC 7591), a consent screen, the authorization-code grant with PKCE (S256 only), tokens bound to
//! one server (RFC 8707), refresh tokens that work once (a reused one ends the connection), and
//! revocation (RFC 7009). Apps are public clients: they have no secret, so the exact redirect
//! address and the PKCE verifier are what tie a sign-in to the app that asked.
//!
//! The handlers are in `crate::handlers`; this is what they share.

use std::collections::HashMap;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::cache;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::hooks::{OauthHooks, server_for};
use crate::models::{OauthClient, OauthConnection};
use crate::tokens::{self, ACCESS_MINUTES};
use cms_kernel::support::fingerprint;

const CODE_MINUTES: i64 = 10;

/// `https://host[:port]` as the client reached this site (behind trusted proxies, as it sent it).
pub fn origin(request: &Request) -> String {
    request.origin()
}

/// The path of `resource` (an address on this site, RFC 8707), or `None` when it's elsewhere.
pub fn resource_path(resource: &str, request: &Request) -> Option<String> {
    let path = resource.trim_end_matches('/').strip_prefix(&origin(request))?;
    path.starts_with('/').then(|| path.to_owned())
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

/// What the app sends to `/oauth/authorize`, and the consent form sends back.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Authorization {
    #[serde(default)]
    response_type: String,
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    pub redirect_uri: String,
    #[serde(default)]
    pub code_challenge: String,
    #[serde(default)]
    code_challenge_method: String,
    state: Option<String>,
    scope: Option<String>,
    resource: Option<String>,
}

/// Why a sign-in can't go ahead: shown on the page when the app or its address can't be trusted,
/// otherwise reported back to the app.
pub enum Refusal {
    Page(&'static str),
    Redirect(String),
}

impl Authorization {
    /// The app that asks and the server it asks for, or why it can't sign in.
    pub async fn check(
        &self,
        request: &Request,
    ) -> laravel::Result<Result<(OauthClient, &'static dyn OauthHooks), Refusal>> {
        let Some(client) = OauthClient::first_where(OauthClient::client_id.eq(self.client_id.as_str())).await? else {
            return Ok(Err(Refusal::Page(
                "This app isn't registered here. Start connecting again from the app.",
            )));
        };
        if client
            .site_id
            .is_some_and(|site| site != cms_kernel::support::sites::current_id())
        {
            return Ok(Err(Refusal::Page(
                "This app isn't registered here. Start connecting again from the app.",
            )));
        }
        if !client.allows_redirect(&self.redirect_uri) {
            return Ok(Err(Refusal::Page(
                "This sign-in would return to an address the app didn't register.",
            )));
        }
        // A malformed request goes back to the app with an error, as the standard says, but only an
        // app staff registered: anyone can register one, and its address isn't one to send people to
        // unasked (RFC 9700 §4.11.2).
        let refuse = |error: &str| match client.site_id {
            Some(_) => Refusal::Redirect(self.back(error, request)),
            None => Refusal::Page(
                "The app asked to connect in a way this site doesn't accept. Start connecting again from the app.",
            ),
        };
        if self.response_type != "code" {
            return Ok(Err(refuse("unsupported_response_type")));
        }
        if self.code_challenge.len() < 43 || self.code_challenge_method != "S256" {
            return Ok(Err(refuse("invalid_request")));
        }
        let path = match &self.resource {
            Some(resource) => match resource_path(resource, request) {
                Some(path) => Some(path),
                None => return Ok(Err(refuse("invalid_target"))),
            },
            None => None,
        };
        let Some(server) = server_for(path.as_deref(), &self.asked()) else {
            return Ok(Err(refuse("invalid_target")));
        };
        Ok(Ok((client, server)))
    }

    /// The scopes the app asked for, in its order.
    pub fn asked(&self) -> Vec<String> {
        self.scope
            .as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_owned)
            .collect()
    }

    /// The app's address with `query` added (and the state and issuer, RFC 9207).
    pub fn redirect(&self, mut query: Vec<(&str, String)>, request: &Request) -> String {
        if let Some(state) = &self.state {
            query.push(("state", state.clone()));
        }
        query.push(("iss", origin(request)));
        let mut url = url::Url::parse(&self.redirect_uri).expect("checked when the app registered");
        url.query_pairs_mut().extend_pairs(query);
        url.to_string()
    }

    pub fn back(&self, error: &str, request: &Request) -> String {
        self.redirect(vec![("error", error.to_owned())], request)
    }
}

/// What a code stands for, kept in the cache until the app trades it for tokens.
#[derive(Serialize, Deserialize)]
pub struct Code {
    pub user_id: u64,
    pub client: u64,
    pub site_id: u64,
    /// The path of the server the tokens are for, such as `/api/mcp`.
    pub resource: String,
    pub redirect_uri: String,
    pub challenge: String,
    pub scopes: String,
}

fn code_key(code: &str) -> String {
    format!("oauth-code:{}", fingerprint::sha256(code))
}

impl Code {
    /// Stores the code for ten minutes and returns it.
    pub async fn issue(self) -> laravel::Result<String> {
        let code = laravel::str::random(48);
        cache::put(&code_key(&code), serde_json::to_string(&self)?, CODE_MINUTES.minutes()).await?;
        Ok(code)
    }

    /// What `code` stands for, once: a second claim, even at the same moment, gets nothing. The
    /// claim is an atomic `add`, as `pull` reads and forgets in two steps.
    pub async fn redeem(code: &str) -> laravel::Result<Option<Code>> {
        let key = code_key(code);
        if !cache::add(&format!("{key}:redeemed"), true, CODE_MINUTES.minutes()).await? {
            return Ok(None);
        }
        let Some(stored) = cache::pull::<String>(&key).await? else {
            return Ok(None);
        };
        Ok(Some(serde_json::from_str(&stored)?))
    }

    /// S256: the verifier's SHA-256, base64url without padding, is the challenge.
    pub fn verified_by(&self, verifier: &str) -> bool {
        if !(43..=128).contains(&verifier.len()) {
            return false;
        }
        let computed = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        constant_time_eq::constant_time_eq(computed.as_bytes(), self.challenge.as_bytes())
    }
}

/// The token and revocation endpoints' form (or JSON) fields.
pub fn fields(request: &Request) -> HashMap<String, String> {
    let body = request.content().map(|bytes| bytes.as_ref()).unwrap_or_default();
    match serde_json::from_slice::<HashMap<String, Value>>(body) {
        Ok(json) => json
            .into_iter()
            .filter_map(|(key, value)| value.as_str().map(|value| (key, value.to_owned())))
            .collect(),
        Err(_) => url::form_urlencoded::parse(body).into_owned().collect(),
    }
}

/// An OAuth error answer (RFC 6749 §5.2).
pub fn error(status: u16, error: &str, description: &str) -> Response {
    Json(json!({ "error": error, "error_description": description }))
        .with_status(status)
        .with_header("cache-control", "no-store")
}

/// A fresh access and refresh token for `connection`, as the token endpoint answers.
pub async fn issued(connection: &OauthConnection) -> laravel::Result<Response> {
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
