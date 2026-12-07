use laravel::model::model;
use laravel::time::Timestamp;

/// One row per security-relevant or administrative action. Written by [`crate::support::audit`].
#[model]
pub struct AuditLog {
    pub id: u64,
    pub actor_id: Option<u64>,
    pub event: String,
    pub description: String,
    pub subject_type: Option<String>,
    pub subject_id: Option<i64>,
    pub properties: Option<serde_json::Value>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: Timestamp,
}
