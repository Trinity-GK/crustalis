use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use cms_kernel::models::{AuditLog, Permission, User};
use cms_kernel::support::audit::{AuditFilters, filtered};
use ts_rs::TS;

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

    let page = filtered(&filters)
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

    // The menu offers the kinds of event this site's log holds: modules add their own.
    let events: Vec<String> = laravel::db::table("audit_logs")
        .filter(laravel::db::col("site_id").eq(cms_kernel::support::sites::current_id()))
        .select(["event"])
        .distinct()
        .pluck("event")
        .await?;
    let kinds: std::collections::BTreeSet<String> = events
        .iter()
        .filter_map(|event| event.split_once('.').map(|(kind, _)| kind.to_owned()))
        .collect();
    let actor_name = match filters.actor {
        Some(id) => User::find(id).await?.map(|actor| actor.name),
        None => None,
    };

    Ok(inertia::render(
        "admin/AuditLog",
        props! {
            logs,
            kinds,
            "filters" => json!({ "event": filters.event.trim(), "actor": filters.actor, "actorName": actor_name }),
        },
    ))
}
