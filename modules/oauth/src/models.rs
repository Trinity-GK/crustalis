use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

/// An app that signs people in: one that registered itself (OAuth dynamic client registration),
/// such as an AI assistant, or one staff registered for their site (Admin → Settings → API).
#[model]
pub struct OauthClient {
    pub id: u64,
    /// The public id the app sends; it has no secret.
    pub client_id: String,
    pub name: String,
    /// A JSON list of the exact addresses sign-ins may return to.
    pub redirect_uris: String,
    /// The site staff registered it for, the only one it signs in to; `None` for an app that
    /// registered itself.
    pub site_id: Option<u64>,
    /// Who registered it, while their account exists.
    pub registered_by: Option<u64>,
    /// What staff let it ask for, space-separated; `None` for an app that registered itself.
    pub scopes: Option<String>,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl OauthClient {
    pub fn redirects(&self) -> Vec<String> {
        serde_json::from_str(&self.redirect_uris).unwrap_or_default()
    }

    /// Whether `uri` is one the app registered, character for character.
    pub fn allows_redirect(&self, uri: &str) -> bool {
        self.redirects().iter().any(|allowed| allowed == uri)
    }

    /// Whether staff registered it, rather than it registering itself.
    pub fn is_registered(&self) -> bool {
        self.site_id.is_some()
    }

    /// The scopes staff let it ask for; none for an app that registered itself.
    pub fn allowed_scopes(&self) -> Vec<&str> {
        self.scopes.as_deref().unwrap_or_default().split_whitespace().collect()
    }
}

/// Someone's connection: an app they let in, or a personal token they made. Revoking it ends
/// every token it holds.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct OauthConnection {
    pub id: u64,
    pub user_id: u64,
    /// The app, for a sign-in; `None` for a personal token.
    pub oauth_client_id: Option<u64>,
    /// The site it was made on, the only one its tokens work for.
    pub site_id: u64,
    pub name: String,
    /// What it may do, space-separated, such as `mcp:read mcp:write`.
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

impl OauthConnection {
    /// Whether it holds `scope`.
    pub fn holds(&self, scope: &str) -> bool {
        self.scopes.split(' ').any(|held| held == scope)
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at.is_some_and(|at| at <= laravel::now().timestamp())
    }
}

/// A token's hash. Access tokens last an hour and refresh tokens 30 days (each used once);
/// personal tokens last until their connection expires.
#[model]
pub struct OauthToken {
    pub id: u64,
    pub oauth_connection_id: u64,
    pub kind: String,
    #[serde(skip)]
    pub token_hash: String,
    pub expires_at: Option<Timestamp>,
    pub used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl OauthToken {
    pub fn is_expired(&self) -> bool {
        self.expires_at.is_some_and(|at| at <= laravel::now().timestamp())
    }
}
