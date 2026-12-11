//! Tools an AI assistant can call to work with the CMS, as the person who connected it. The mcp
//! module serves them over the Model Context Protocol; the kernel adds the core's (content and its
//! translations, revisions, approvals and trash; tags, media, people, settings, the audit log,
//! system status) and each switched-on module its own
//! (`Module::tools`).
//!
//! A tool does what the admin screens do, through the same code: the same permissions and
//! policies, the current site only, the same checks before publishing, and the same audit entries.
//! Tools that change things are only offered to connections allowed to write.

mod content;
mod content_model;
mod editorial;
mod globals;
mod site;

use std::future::Future;
use std::pin::Pin;

use laravel::config::Config;
use laravel::validation::InvalidInput;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::models::{Permission, User};
use crate::modules;

/// What a tool's run yields: a JSON value the assistant reads.
pub type ToolFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Value>> + Send + 'a>>;

/// What a tool does to the site, which decides who may call it and how clients present it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Only reads.
    Read,
    /// Creates or changes things; needs a connection allowed to write.
    Write,
    /// Removes things (to the trash where there is one); needs a connection allowed to write.
    Remove,
}

pub struct Tool {
    /// `snake_case`, unique. A module's tools start with its name: `comments_moderate`.
    pub name: &'static str,
    pub title: &'static str,
    /// What it does and when to use it, for the assistant.
    pub description: &'static str,
    /// The JSON Schema of its arguments, as JSON text.
    pub input: &'static str,
    pub effect: Effect,
    /// Offered only to people who hold it. The tool still checks what it touches itself.
    pub permission: Option<Permission>,
    pub run: for<'a> fn(&'a User, Value) -> ToolFuture<'a>,
}

impl Tool {
    pub fn writes(&self) -> bool {
        self.effect != Effect::Read
    }

    /// The tool as MCP's `tools/list` describes it.
    pub fn describe(&self) -> Value {
        json!({
            "name": self.name,
            "title": self.title,
            "description": self.description,
            "inputSchema": serde_json::from_str::<Value>(self.input).unwrap_or_else(|_| json!({ "type": "object" })),
            "annotations": {
                "title": self.title,
                "readOnlyHint": self.effect == Effect::Read,
                "destructiveHint": self.effect == Effect::Remove,
                "openWorldHint": false,
            },
        })
    }
}

/// The core's tools and every switched-on module's.
pub fn all(config: &Config) -> Vec<&'static Tool> {
    let core = content::TOOLS
        .iter()
        .chain(content_model::TOOLS.iter())
        .chain(editorial::TOOLS.iter())
        .chain(globals::TOOLS.iter())
        .chain(site::TOOLS.iter());
    let from_modules = modules::enabled(config)
        .into_iter()
        .flat_map(|module| module.tools().iter());
    core.chain(from_modules).collect()
}

/// The tools `user` may call: they're staff, hold each tool's permission, and the connection may
/// write for those that change things.
pub async fn offered(user: &User, config: &Config, can_write: bool) -> laravel::Result<Vec<&'static Tool>> {
    if !user.can_do(Permission::AdminAccess).await? {
        return Ok(Vec::new());
    }

    let mut offered = Vec::new();
    for tool in all(config) {
        if tool.writes() && !can_write {
            continue;
        }
        if let Some(permission) = tool.permission
            && !user.can_do(permission).await?
        {
            continue;
        }
        offered.push(tool);
    }
    Ok(offered)
}

/// Runs the tool `name` for `user`. `Err` is a message for the assistant: what was wrong with the
/// request, or that it isn't allowed. Failures inside the CMS are reported, not described.
pub async fn call(user: &User, config: &Config, can_write: bool, name: &str, args: Value) -> Result<Value, String> {
    let offered = offered(user, config, true).await.map_err(|error| explain(&error))?;
    let Some(tool) = offered.into_iter().find(|tool| tool.name == name) else {
        return Err(format!("There's no tool named \"{name}\" that you can use."));
    };
    if tool.writes() && !can_write {
        return Err("This connection may only read. Reconnect it with write access to make changes.".to_owned());
    }

    let args = match args {
        Value::Null => json!({}),
        args => args,
    };
    (tool.run)(user, args).await.map_err(|error| explain(&error))
}

/// Reads a tool's arguments into `T`, or says what doesn't fit.
pub fn args<T: DeserializeOwned>(args: Value) -> laravel::Result<T> {
    serde_json::from_value(args).map_err(|error| laravel::abort_with(422, format!("The arguments don't fit: {error}.")))
}

/// What the assistant is told when a tool fails.
pub fn explain(error: &laravel::Error) -> String {
    if let Some(invalid) = error.downcast_ref::<InvalidInput>() {
        let problems: Vec<String> = invalid
            .errors()
            .iter()
            .flat_map(|(field, messages)| messages.iter().map(move |message| format!("{field}: {message}")))
            .collect();
        return format!("That wasn't saved. {}", problems.join(" "));
    }

    match error.status().as_u16() {
        401 | 403 => "You aren't allowed to do that.".to_owned(),
        404 => "That doesn't exist (or isn't on this site).".to_owned(),
        status if status < 500 => match error.to_string() {
            message if message.is_empty() => format!("The CMS refused that ({status})."),
            message => message,
        },
        _ => {
            laravel::report(error.clone());
            "Something went wrong in the CMS; it has been reported.".to_owned()
        }
    }
}

/// `limit` for a list, between 1 and 100 (20 when left out).
pub fn limit(limit: Option<u64>) -> u64 {
    limit.unwrap_or(20).clamp(1, 100)
}
