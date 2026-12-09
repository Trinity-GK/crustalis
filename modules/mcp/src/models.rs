use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

/// An AI app that registered itself to sign people in (OAuth dynamic client registration).
#[model]
pub struct McpClient {
    pub id: u64,
    /// The public id the app sends; it has no secret.
    pub client_id: String,
    pub name: String,
    /// A JSON list of the exact addresses sign-ins may return to.
    pub redirect_uris: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl McpClient {
    pub fn redirects(&self) -> Vec<String> {
        serde_json::from_str(&self.redirect_uris).unwrap_or_default()
    }

    /// Whether `uri` is one the app registered, character for character.
    pub fn allows_redirect(&self, uri: &str) -> bool {
        self.redirects().iter().any(|allowed| allowed == uri)
    }
}

/// Someone's connection: an app they let in, or a personal token they made. Revoking it ends
/// every token it holds.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct McpConnection {
    pub id: u64,
    pub user_id: u64,
    /// The app, for a sign-in; `None` for a personal token.
    pub mcp_client_id: Option<u64>,
    /// The site it was made on, the only one its tokens work for.
    pub site_id: u64,
    pub name: String,
    /// `mcp:read`, or `mcp:read mcp:write`.
    pub scopes: String,
    #[ts(type = "string | null")]
    pub last_used_at: Option<Timestamp>,
    #[ts(type = "string | null")]
    pub expires_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl McpConnection {
    pub fn can_write(&self) -> bool {
        self.scopes.split(' ').any(|scope| scope == crate::tokens::WRITE)
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at.is_some_and(|at| at <= laravel::now().timestamp())
    }
}

/// A token's hash. Access tokens last an hour and refresh tokens 30 days (each used once);
/// personal tokens last until their connection expires.
#[model]
pub struct McpToken {
    pub id: u64,
    pub mcp_connection_id: u64,
    pub kind: String,
    #[serde(skip)]
    pub token_hash: String,
    pub expires_at: Option<Timestamp>,
    pub used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl McpToken {
    pub fn is_expired(&self) -> bool {
        self.expires_at.is_some_and(|at| at <= laravel::now().timestamp())
    }
}
