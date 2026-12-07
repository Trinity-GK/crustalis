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
        serde_json::from_str::<Vec<String>>(&self.abilities)
            .unwrap_or_default()
            .iter()
            .any(|granted| granted == "*" || granted == ability)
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
