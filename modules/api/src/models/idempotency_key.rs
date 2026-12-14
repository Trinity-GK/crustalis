use laravel::model::model;
use laravel::time::Timestamp;

/// The first answer to an `Idempotency-Key` a token sent. `status` is `0` while that request runs.
#[model(table = "api_idempotency_keys")]
pub struct IdempotencyKey {
    pub id: u64,
    pub token_id: u64,
    pub key: String,
    /// A hash of the method, path and body, so the same key can't be reused for another request.
    pub fingerprint: String,
    pub status: i64,
    /// The answer as JSON: `{ "headers": [[name, value]], "body": … }`.
    pub response: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
