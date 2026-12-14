use laravel::model::model;
use laravel::time::Timestamp;

/// The first answer to an `Idempotency-Key` a credential sent: a personal token or an app's
/// connection, one of the two. `status` is `0` while that request runs.
#[model(table = "api_idempotency_keys")]
pub struct IdempotencyKey {
    pub id: u64,
    pub token_id: Option<u64>,
    pub oauth_connection_id: Option<u64>,
    pub key: String,
    /// A hash of the method, path and body, so the same key can't be reused for another request.
    pub fingerprint: String,
    pub status: i64,
    /// The answer as JSON: `{ "headers": [[name, value]], "body": … }`.
    pub response: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
