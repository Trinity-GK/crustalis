//! The assistant's view of Admin → Webhooks. The signing secrets stay out of it.

use serde_json::{Value, json};

use crate::models::Webhook;
use cms_kernel::models::{Permission, User};
use cms_kernel::tools::{Effect, Tool, ToolFuture};

pub const TOOLS: &[Tool] = &[Tool {
    name: "webhooks_list",
    title: "List webhooks",
    description: "Lists the webhooks: the addresses told about content changes, whether each is active, the events sent and how the latest delivery went. Use it to check why another system isn't hearing about changes.",
    input: r#"{"type":"object","properties":{}}"#,
    effect: Effect::Read,
    permission: Some(Permission::SettingsManage),
    run: list,
}];

/// What every active webhook is sent (see `listeners`), besides the `ping` of "Send a test".
const EVENTS: [&str; 4] = ["page.created", "page.updated", "page.deleted", "page.went_live"];

fn list(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let webhooks: Vec<Value> = Webhook::on_site()
            .order_by(Webhook::id)
            .get()
            .await?
            .into_iter()
            .map(|webhook| {
                json!({
                    "id": webhook.id,
                    "name": webhook.name,
                    "url": webhook.url,
                    "active": webhook.active,
                    "events": EVENTS,
                    "last_status": webhook.last_status,
                    "last_delivered_at": webhook.last_delivered_at,
                })
            })
            .collect();
        Ok(json!({ "webhooks": webhooks }))
    })
}
