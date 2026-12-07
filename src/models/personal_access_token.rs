use laravel::model::model;
use laravel::time::Timestamp;

/// An API token. Only a SHA-256 hash of the token is stored; the plain text is shown once, at creation.
#[model]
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
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PersonalAccessToken {
    pub fn can(&self, ability: &str) -> bool {
        serde_json::from_str::<Vec<String>>(&self.abilities)
            .unwrap_or_default()
            .iter()
            .any(|granted| granted == "*" || granted == ability)
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires| expires <= laravel::now().timestamp())
    }
}
