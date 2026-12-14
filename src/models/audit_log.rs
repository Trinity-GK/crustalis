use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

/// One row per security-relevant or administrative action. Written by [`crate::support::audit`].
/// Entries are written in English and translated when shown, so the log reads the same whatever
/// language the person who caused it was using.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct AuditLog {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub actor_id: Option<u64>,
    pub event: String,
    pub description: String,
    pub subject_type: Option<String>,
    pub subject_id: Option<i64>,
    pub properties: Option<serde_json::Value>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    /// What made the entry when that's more exact than its actor, such as `api_token:12`
    /// ([`crate::support::audit::source`]).
    pub source: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
}

crate::site_owned!(AuditLog);

impl AuditLog {
    /// This entry with its description in the current request's language.
    pub fn translated(mut self) -> Self {
        self.description = crate::support::i18n::trans(&self.description);
        self
    }
}
