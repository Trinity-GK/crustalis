//! The assistant's view of Admin → Settings → Scripts. Read only: a script runs in every
//! consenting visitor's browser, so adding or changing one stays a person's decision in the admin.

use serde_json::{Value, json};

use crate::models::ThirdPartyScript;
use cms_kernel::models::{Permission, User};
use cms_kernel::tools::{Effect, Tool, ToolFuture};

pub const TOOLS: &[Tool] = &[Tool {
    name: "consent_scripts_list",
    title: "List third-party scripts",
    description: "The analytics and marketing scripts this site loads for visitors who agree in the consent banner: name, address, category, the other origins each sends data to, and whether it's on. Scripts are added and changed by a person under Admin → Settings → Scripts.",
    input: r#"{"type":"object","properties":{}}"#,
    effect: Effect::Read,
    permission: Some(Permission::SettingsManage),
    run: list,
}];

fn list(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let scripts: Vec<Value> = ThirdPartyScript::on_site()
            .order_by(ThirdPartyScript::id)
            .get()
            .await?
            .into_iter()
            .map(|script| {
                json!({
                    "name": script.name,
                    "url": script.url,
                    "category": script.category,
                    "sends_data_to": script.connect_origins.split_whitespace().collect::<Vec<_>>(),
                    "active": script.active,
                })
            })
            .collect();
        Ok(json!({ "scripts": scripts }))
    })
}
