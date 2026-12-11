//! The assistant's tools for Admin → Plugins, through the same checks. Installing and removing
//! stay in the admin: a package is reviewed by a person before it's trusted.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::MANAGE;
use crate::admin::{all, configure, summary, switch, values};
use crate::registry;
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "plugins_list",
        title: "List plugins",
        description: "Lists the installed plugins: whether each is on for this site, what it adds (permissions, settings, page blocks with an example of each fence, sidebar links, allowed origins, languages) and its settings here. Write a plugin's block in a page body as a fenced block named after its kind.",
        input: r#"{"type":"object","properties":{}}"#,
        effect: Effect::Read,
        permission: Some(MANAGE),
        run: list,
    },
    Tool {
        name: "plugins_switch",
        title: "Switch a plugin on or off",
        description: "Switches an installed plugin on or off for this site, by its key from plugins_list. While it's on, its blocks render in pages, its permissions can be granted and its sidebar links show.",
        input: r#"{"type":"object","properties":{"key":{"type":"string"},"enabled":{"type":"boolean"}},"required":["key","enabled"]}"#,
        effect: Effect::Write,
        permission: Some(MANAGE),
        run: switch_one,
    },
    Tool {
        name: "plugins_configure",
        title: "Change a plugin's settings",
        description: "Saves an installed plugin's settings on this site, by its key from plugins_list. Send every setting: a missing toggle is off and missing text is empty. Values are checked like the form's.",
        input: r#"{"type":"object","properties":{"key":{"type":"string"},"values":{"type":"object","description":"Each setting's value by its key: text, a boolean or a whole number."}},"required":["key","values"]}"#,
        effect: Effect::Write,
        permission: Some(MANAGE),
        run: configure_one,
    },
];

#[derive(Deserialize)]
struct Switch {
    key: String,
    enabled: bool,
}

#[derive(Deserialize)]
struct Configure {
    key: String,
    values: Map<String, Value>,
}

fn list(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let mut plugins = Vec::new();
        for (row, plugin) in all().await? {
            let stored = values(&row, &plugin).await?;
            let settings: Map<String, Value> = plugin
                .settings
                .iter()
                .map(|setting| {
                    let value = stored.get(setting.key).map_or("", String::as_str);
                    (setting.key.to_owned(), registry::as_json(setting, value))
                })
                .collect();
            let mut described = serde_json::to_value(summary(&row, &plugin))?;
            described["settingValues"] = Value::Object(settings);
            plugins.push(described);
        }
        Ok(json!({ "plugins": plugins }))
    })
}

fn switch_one(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let input: Switch = args(input)?;
        let (row, _) = find(&input.key).await?;
        switch(user, &row, input.enabled).await?;
        Ok(json!({ "key": row.key, "enabled": input.enabled }))
    })
}

fn configure_one(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let input: Configure = args(input)?;
        let (row, plugin) = find(&input.key).await?;
        configure(user, &row, &plugin, &input.values).await?;
        Ok(json!({ "key": row.key, "saved": true }))
    })
}

async fn find(key: &str) -> laravel::Result<(crate::models::Plugin, std::sync::Arc<registry::Loaded>)> {
    all()
        .await?
        .into_iter()
        .find(|(row, _)| row.key == key)
        .ok_or_else(|| laravel::abort_with(404, "No installed plugin has this key."))
}
