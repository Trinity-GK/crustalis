//! The audit log: who did what, to what, from where. Recording never fails the caller; a failed
//! write is reported to the error handler instead, so an outage in logging can't block a login.

use laravel::model::create;
use serde_json::{Value, json};

use crate::models::AuditLog;
use crate::support::request_info;
use laravel::prelude::*;

const VIA: &str = "audit.via";
const SOURCE: &str = "audit.source";

/// Marks everything recorded for the rest of the request as done through `channel`, such as
/// "AI assistant (Desk Assistant)": each entry gets `"via": channel` in its properties.
pub fn via(channel: impl Into<String>) {
    laravel::context::add(VIA, channel.into());
}

/// Marks everything recorded for the rest of the request as made by `source`, such as
/// `api_token:12`, so a list can find one token's or app's entries even after it's renamed.
pub fn source(source: impl Into<String>) {
    laravel::context::add(SOURCE, source.into());
}

pub struct Entry {
    pub event: &'static str,
    pub description: String,
    pub actor_id: Option<u64>,
    pub subject: Option<(&'static str, i64)>,
    pub properties: Option<Value>,
}

impl Entry {
    pub fn new(event: &'static str, description: impl Into<String>) -> Self {
        Self {
            event,
            description: description.into(),
            actor_id: None,
            subject: None,
            properties: None,
        }
    }

    pub fn by(mut self, actor_id: u64) -> Self {
        self.actor_id = Some(actor_id);
        self
    }

    pub fn on(mut self, subject_type: &'static str, subject_id: impl TryInto<i64>) -> Self {
        self.subject = subject_id.try_into().ok().map(|id| (subject_type, id));
        self
    }

    pub fn with(mut self, properties: Value) -> Self {
        self.properties = Some(properties);
        self
    }

    pub async fn record(self) {
        if let Err(error) = write(self).await {
            laravel::report(error);
        }
    }
}

async fn write(entry: Entry) -> laravel::Result<()> {
    let properties = match (entry.properties, laravel::context::get::<String>(VIA)) {
        (properties, None) => properties,
        (Some(Value::Object(mut properties)), Some(via)) => {
            properties.insert("via".to_owned(), json!(via));
            Some(Value::Object(properties))
        }
        (Some(other), Some(via)) => Some(json!({ "value": other, "via": via })),
        (None, Some(via)) => Some(json!({ "via": via })),
    };

    create!(AuditLog {
        actor_id: entry.actor_id,
        event: entry.event,
        description: truncate(&entry.description, 500),
        subject_type: entry.subject.map(|(kind, _)| kind),
        subject_id: entry.subject.map(|(_, id)| id),
        properties,
        ip_address: request_info::ip(),
        user_agent: request_info::user_agent(),
        source: laravel::context::get::<String>(SOURCE),
        created_at: laravel::now(),
    })
    .await?;

    Ok(())
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// How long the audit log keeps entries before the scheduler prunes them.
pub const RETENTION_DAYS: i64 = 365;

#[laravel::query]
pub struct AuditFilters {
    #[default]
    pub event: String,
    pub actor: Option<u64>,
    /// Only what one source made, such as `api_token:12`.
    #[default]
    pub source: String,
}

/// The site's entries as the list's filters narrow them; Admin → Audit log lists them and the exports module downloads the same.
pub fn filtered(filters: &AuditFilters) -> laravel::db::Builder<AuditLog> {
    let mut query = AuditLog::on_site();

    let event = filters.event.trim().to_owned();
    if !event.is_empty() {
        query = query.filter(AuditLog::event.like(format!("{}%", event.replace('%', ""))));
    }

    if let Some(actor) = filters.actor {
        query = query.filter(AuditLog::actor_id.eq(actor));
    }

    let source = filters.source.trim();
    if !source.is_empty() {
        query = query.filter(AuditLog::source.eq(source.to_owned()));
    }

    query
}

/// Deletes the entries older than [`RETENTION_DAYS`] (the scheduled maintenance).
pub async fn prune() -> laravel::Result<u64> {
    let cutoff = laravel::now().minus(RETENTION_DAYS.days()).timestamp();

    AuditLog::query().filter(AuditLog::created_at.lt(cutoff)).delete().await
}
