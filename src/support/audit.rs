//! The audit log: who did what, to what, from where. Recording never fails the caller; a failed
//! write is reported to the error handler instead, so an outage in logging can't block a login.

use laravel::model::create;
use serde_json::Value;

use crate::models::AuditLog;
use crate::support::request_info;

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
    create!(AuditLog {
        actor_id: entry.actor_id,
        event: entry.event,
        description: truncate(&entry.description, 500),
        subject_type: entry.subject.map(|(kind, _)| kind),
        subject_id: entry.subject.map(|(_, id)| id),
        properties: entry.properties,
        ip_address: request_info::ip(),
        user_agent: request_info::user_agent(),
        created_at: laravel::now(),
    })
    .await?;

    Ok(())
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}
