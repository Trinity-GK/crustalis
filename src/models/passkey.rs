use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

/// A passkey someone signs in with: a key pair kept on their phone, laptop or security key. Only
/// the public key is stored here.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct Passkey {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    #[serde(skip)]
    pub credential_id: String,
    #[serde(skip)]
    pub user_handle: String,
    #[serde(skip)]
    pub static_state: String,
    #[serde(skip)]
    pub dynamic_state: String,
    #[ts(type = "string | null")]
    pub last_used_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}
