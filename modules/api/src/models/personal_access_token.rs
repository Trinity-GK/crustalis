use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

/// An API token. Only a SHA-256 hash of the token is stored; the plain text is shown once, at creation.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct PersonalAccessToken {
    pub id: u64,
    pub user_id: u64,
    /// The site the token was made on, and the only one it works on. `None` for tokens made before
    /// 2.1, which work on every site.
    pub site_id: Option<u64>,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    /// The first characters of the token, so users can tell their tokens apart.
    pub prefix: String,
    /// A JSON array of abilities, like `["pages:read"]`.
    pub abilities: String,
    #[ts(type = "string | null")]
    pub last_used_at: Option<Timestamp>,
    #[ts(type = "string | null")]
    pub expires_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl PersonalAccessToken {
    pub fn can(&self, ability: &str) -> bool {
        crate::guard::grants(&self.scopes(), ability)
    }

    pub fn scopes(&self) -> Vec<String> {
        serde_json::from_str(&self.abilities).unwrap_or_default()
    }

    /// Whether the token may be used on `site`.
    pub fn serves_site(&self, site: u64) -> bool {
        self.site_id.is_none_or(|own| own == site)
    }

    /// Revokes every token a user has. A new password means anything issued under the old one
    /// may be in the wrong hands, so tokens go with the old sessions.
    pub async fn revoke_all(user_id: u64) -> laravel::Result<u64> {
        Self::query().filter(Self::user_id.eq(user_id)).delete().await
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires| expires <= laravel::now().timestamp())
    }
}
