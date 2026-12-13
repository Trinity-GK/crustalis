//! The core's audit log, as its page filters it.

use laravel::prelude::*;

use cms_kernel::http::handlers::admin::audit_logs::{AuditFilters, filtered};
use cms_kernel::models::User;
use cms_kernel::modules::exports::Table;

pub async fn table(request: &Request) -> laravel::Result<Table> {
    let filters: AuditFilters = request.query().await?;
    let logs = filtered(&filters)
        .order_by(cms_kernel::models::AuditLog::id.desc())
        .get()
        .await?;
    let actors = User::find_many(logs.iter().filter_map(|log| log.actor_id).collect::<Vec<_>>()).await?;

    let mut table = Table::new(&["When", "Who", "Event", "What happened", "IP address"]);
    for log in logs {
        let log = log.translated();
        let actor = log
            .actor_id
            .and_then(|id| actors.iter().find(|actor| actor.id == id))
            .map(|actor| format!("{} ({})", actor.name, actor.email));
        table.push(vec![
            log.created_at.into(),
            actor.into(),
            log.event.into(),
            log.description.into(),
            log.ip_address.into(),
        ]);
    }

    Ok(table)
}
