use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::models::{AuditLog, Permission, User};
use ts_rs::TS;

/// How long the audit log keeps entries before the scheduler prunes them.
pub const RETENTION_DAYS: i64 = 365;

#[laravel::query]
pub struct AuditFilters {
    #[default]
    event: String,
    actor: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[derive(TS)]
#[ts(export, rename = "AuditEntry")]
struct Row {
    #[serde(flatten)]
    log: AuditLog,
    actor_name: Option<String>,
}

pub async fn index(user: Authenticated<User>, Query(filters): Query<AuditFilters>) -> laravel::Result<Page> {
    laravel::abort_unless(user.can_do(Permission::AuditView).await?, 403)?;

    let mut query = AuditLog::on_site();

    let event = filters.event.trim().to_owned();
    if !event.is_empty() {
        query = query.filter(AuditLog::event.like(format!("{}%", event.replace('%', ""))));
    }

    if let Some(actor) = filters.actor {
        query = query.filter(AuditLog::actor_id.eq(actor));
    }

    let page = query
        .order_by(AuditLog::id.desc())
        .paginate(50)
        .await?
        .with_query_string();

    let actor_ids: Vec<u64> = page.items().iter().filter_map(|log| log.actor_id).collect();
    let actors = User::find_many(actor_ids).await?;

    let logs = page.map(|log| Row {
        actor_name: log
            .actor_id
            .and_then(|id| actors.iter().find(|actor| actor.id == id))
            .map(|actor| format!("{} ({})", actor.name, actor.email)),
        log: log.translated(),
    });

    Ok(inertia::render(
        "admin/AuditLog",
        props! { logs, "filters" => json!({ "event": event, "actor": filters.actor }) },
    ))
}

pub async fn prune() -> laravel::Result<u64> {
    let cutoff = laravel::now().minus(RETENTION_DAYS.days()).timestamp();

    AuditLog::query().filter(AuditLog::created_at.lt(cutoff)).delete().await
}
