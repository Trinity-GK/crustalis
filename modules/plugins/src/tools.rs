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
    Tool {
        name: "plugins_call",
        title: "Use a plugin's tool",
        description: "Runs a tool a plugin's code offers, on this site. plugins_list gives each plugin's tools under code.tools (the key is the tool's name, the label what it does). Arguments are a JSON object; the answer is the plugin's JSON.",
        input: r#"{"type":"object","properties":{"key":{"type":"string","description":"The plugin's key."},"tool":{"type":"string"},"arguments":{"type":"object"}},"required":["key","tool"]}"#,
        effect: Effect::Write,
        permission: None,
        run: call,
    },
];

#[derive(Deserialize)]
struct Switch {
    key: String,
    enabled: bool,
}

#[derive(Deserialize)]
struct Call {
    key: String,
    tool: String,
    #[serde(default)]
    arguments: Option<Value>,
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

fn call(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let input: Call = args(input)?;
        let active = registry::here()
            .into_iter()
            .find(|active| active.plugin.manifest.id == input.key)
            .ok_or_else(|| laravel::abort_with(404, "No plugin with this key is on for this site."))?;
        let tool = active
            .plugin
            .manifest
            .code
            .as_ref()
            .and_then(|code| code.tools.iter().find(|tool| tool.name == input.tool))
            .ok_or_else(|| laravel::abort_with(404, "The plugin has no tool with this name."))?;
        let allowed = match &tool.permission {
            Some(key) => match cms_kernel::models::Permission::from_key(key) {
                Some(permission) => user.can_do(permission).await?,
                None => false,
            },
            None => true,
        };
        laravel::abort_unless(allowed, 403)?;
        let code = active
            .plugin
            .code
            .as_ref()
            .ok_or_else(|| laravel::abort_with(404, "The plugin has no code."))?;

        let arguments = input.arguments.unwrap_or_else(|| json!({})).to_string();
        match code
            .call_tool(&active.caller, crate::runtime::user(user), &tool.name, &arguments)
            .await
        {
            Some(Ok(answer)) => Ok(serde_json::from_str(&answer).unwrap_or(Value::String(answer))),
            Some(Err(message)) => Err(laravel::abort_with(422, message)),
            None => Err(laravel::abort_with(503, "The plugin couldn't answer.")),
        }
    })
}

async fn find(key: &str) -> laravel::Result<(crate::models::Plugin, std::sync::Arc<registry::Loaded>)> {
    all()
        .await?
        .into_iter()
        .find(|(row, _)| row.key == key)
        .ok_or_else(|| laravel::abort_with(404, "No installed plugin has this key."))
}
