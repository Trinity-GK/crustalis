//! A conversation with tools, for modules that let the model act rather than only write: the
//! assistant module asks with [`converse`], runs the tools the model calls, and asks again with
//! their results. Anthropic gets `tools` and `tool_use` blocks; OpenAI and compatible services get
//! `tools` and `tool_calls`. The turns are plain data, so a module can keep a conversation between
//! requests. Every step counts against the same monthly budget as [`crate::complete`].

use laravel::http::client;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::provider::{ANTHROPIC, ANTHROPIC_VERSION, Failure, Kind, Provider, WITH_EFFORT, WITH_FALLBACKS};
use crate::usage;

/// A tool the model may call: its name, what it's for, and the JSON Schema of its arguments.
#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input: Value,
}

/// One tool call the model asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

/// What a tool call gave back: the text the model reads, and whether it failed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub failed: bool,
}

/// A turn of the conversation, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum Turn {
    User {
        text: String,
    },
    Assistant {
        text: String,
        #[serde(default)]
        calls: Vec<Call>,
    },
    /// The outcomes of the previous turn's calls, one for each.
    Tools {
        outcomes: Vec<Outcome>,
    },
}

#[derive(Debug, Clone)]
pub struct Chat<'a> {
    pub system: &'a str,
    pub turns: &'a [Turn],
    pub tools: &'a [ToolSpec],
}

/// The model's next turn: what it says, and the tools it wants run before it goes on.
#[derive(Debug, Clone)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<Call>,
    pub tokens: i64,
}

impl Reply {
    pub fn turn(&self) -> Turn {
        Turn::Assistant {
            text: self.text.clone(),
            calls: self.calls.clone(),
        }
    }
}

/// Asks the chosen provider for the next turn, if the month's budget allows, and counts what it used.
pub async fn converse(chat: &Chat<'_>) -> Result<Reply, Failure> {
    let Some(provider) = Provider::current().await? else {
        return Err(Failure::NotSetUp);
    };
    if usage::spent().await? {
        return Err(Failure::OverBudget);
    }

    let reply = match provider.kind {
        Kind::Anthropic => anthropic(&provider, chat).await?,
        Kind::OpenAi | Kind::Compatible => openai(&provider, chat).await?,
    };
    usage::record(reply.tokens).await?;

    Ok(Reply {
        text: reply.text.trim().to_owned(),
        ..reply
    })
}

async fn anthropic(provider: &Provider, chat: &Chat<'_>) -> Result<Reply, Failure> {
    let model = provider.model(false);
    let mut tools: Vec<Value> = chat
        .tools
        .iter()
        .map(|tool| json!({ "name": tool.name, "description": tool.description, "input_schema": tool.input }))
        .collect();
    // The instructions and tools are the same at every step, so the provider caches them.
    if let Some(last) = tools.last_mut() {
        last["cache_control"] = json!({ "type": "ephemeral" });
    }
    let mut body = json!({
        "model": model,
        "max_tokens": 8000,
        "system": [{ "type": "text", "text": chat.system, "cache_control": { "type": "ephemeral" } }],
        "messages": anthropic_messages(chat.turns),
        "tools": tools,
    });
    if WITH_EFFORT.iter().any(|prefix| model.starts_with(prefix)) {
        body["output_config"] = json!({ "effort": "medium" });
    }
    let mut request = client::post(ANTHROPIC)
        .header("x-api-key", provider.key.as_deref().unwrap_or_default())
        .header("anthropic-version", ANTHROPIC_VERSION)
        .timeout(120.seconds());
    if WITH_FALLBACKS.contains(&model) {
        body["fallbacks"] = json!("default");
        request = request.header("anthropic-beta", "server-side-fallback-2026-07-01");
    }

    let reply = answered("Anthropic", request.json(body).await?)?;
    if reply["stop_reason"] == "refusal" {
        return Err(Failure::Refused);
    }
    let blocks = reply["content"].as_array().cloned().unwrap_or_default();
    let text = blocks
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect();
    let calls = blocks
        .iter()
        .filter(|block| block["type"] == "tool_use")
        .map(|block| Call {
            id: block["id"].as_str().unwrap_or_default().to_owned(),
            name: block["name"].as_str().unwrap_or_default().to_owned(),
            arguments: block["input"].clone(),
        })
        .collect();
    let usage = &reply["usage"];
    let tokens = [
        "input_tokens",
        "output_tokens",
        "cache_creation_input_tokens",
        "cache_read_input_tokens",
    ]
    .iter()
    .map(|key| usage[key].as_i64().unwrap_or_default())
    .sum();

    Ok(Reply { text, calls, tokens })
}

fn anthropic_messages(turns: &[Turn]) -> Vec<Value> {
    turns
        .iter()
        .map(|turn| match turn {
            Turn::User { text } => json!({ "role": "user", "content": text }),
            Turn::Assistant { text, calls } => {
                let mut content = Vec::new();
                if !text.is_empty() {
                    content.push(json!({ "type": "text", "text": text }));
                }
                content.extend(calls.iter().map(|call| {
                    json!({ "type": "tool_use", "id": call.id, "name": call.name, "input": object(&call.arguments) })
                }));
                json!({ "role": "assistant", "content": content })
            }
            Turn::Tools { outcomes } => json!({
                "role": "user",
                "content": outcomes
                    .iter()
                    .map(|outcome| json!({
                        "type": "tool_result",
                        "tool_use_id": outcome.id,
                        "content": outcome.text,
                        "is_error": outcome.failed,
                    }))
                    .collect::<Vec<_>>(),
            }),
        })
        .collect()
}

async fn openai(provider: &Provider, chat: &Chat<'_>) -> Result<Reply, Failure> {
    let base = provider.openai_base();
    let mut request = client::post(format!("{base}/v1/chat/completions")).timeout(120.seconds());
    if let Some(key) = &provider.key {
        request = request.header("authorization", format!("Bearer {key}"));
    }
    let mut messages = vec![json!({ "role": "system", "content": chat.system })];
    messages.extend(openai_messages(chat.turns));
    let tools: Vec<Value> = chat
        .tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "function": { "name": tool.name, "description": tool.description, "parameters": tool.input },
            })
        })
        .collect();

    let reply = answered(
        base,
        request
            .json(json!({ "model": provider.model(false), "messages": messages, "tools": tools }))
            .await?,
    )?;
    let choice = &reply["choices"][0];
    if choice["finish_reason"] == "content_filter" || choice["message"]["refusal"].is_string() {
        return Err(Failure::Refused);
    }
    let calls = choice["message"]["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|call| Call {
            id: call["id"].as_str().unwrap_or_default().to_owned(),
            name: call["function"]["name"].as_str().unwrap_or_default().to_owned(),
            // OpenAI sends the arguments as JSON text.
            arguments: call["function"]["arguments"]
                .as_str()
                .and_then(|text| serde_json::from_str(text).ok())
                .unwrap_or_else(|| json!({})),
        })
        .collect();

    Ok(Reply {
        text: choice["message"]["content"].as_str().unwrap_or_default().to_owned(),
        calls,
        tokens: reply["usage"]["total_tokens"].as_i64().unwrap_or_default(),
    })
}

fn openai_messages(turns: &[Turn]) -> Vec<Value> {
    turns
        .iter()
        .flat_map(|turn| match turn {
            Turn::User { text } => vec![json!({ "role": "user", "content": text })],
            Turn::Assistant { text, calls } if calls.is_empty() => {
                vec![json!({ "role": "assistant", "content": text })]
            }
            Turn::Assistant { text, calls } => vec![json!({
                "role": "assistant",
                "content": (!text.is_empty()).then_some(text),
                "tool_calls": calls
                    .iter()
                    .map(|call| json!({
                        "id": call.id,
                        "type": "function",
                        "function": { "name": call.name, "arguments": object(&call.arguments).to_string() },
                    }))
                    .collect::<Vec<_>>(),
            })],
            Turn::Tools { outcomes } => outcomes
                .iter()
                .map(|outcome| json!({ "role": "tool", "tool_call_id": outcome.id, "content": outcome.text }))
                .collect(),
        })
        .collect()
}

/// Tool arguments are always an object, even when the model sent none.
fn object(arguments: &Value) -> Value {
    match arguments {
        Value::Object(_) => arguments.clone(),
        _ => json!({}),
    }
}

/// The provider's JSON answer, or why it failed, for the log.
fn answered(provider: &str, response: client::Response) -> Result<Value, Failure> {
    let reply: Value = response.json().unwrap_or(Value::Null);
    if !response.successful() {
        return Err(Failure::Unavailable(format!(
            "{provider} answered {}: {}",
            response.status(),
            reply["error"]["message"]
                .as_str()
                .map_or_else(|| response.text().into_owned(), str::to_owned)
        )));
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conversation() -> Vec<Turn> {
        vec![
            Turn::User {
                text: "List the drafts".into(),
            },
            Turn::Assistant {
                text: String::new(),
                calls: vec![Call {
                    id: "call_1".into(),
                    name: "content_list".into(),
                    arguments: json!({ "status": "draft" }),
                }],
            },
            Turn::Tools {
                outcomes: vec![Outcome {
                    id: "call_1".into(),
                    text: "[]".into(),
                    failed: false,
                }],
            },
        ]
    }

    #[test]
    fn anthropic_gets_tool_use_and_tool_result_blocks() {
        let messages = anthropic_messages(&conversation());

        assert_eq!(messages[1]["content"][0]["type"], "tool_use");
        assert_eq!(messages[1]["content"][0]["input"]["status"], "draft");
        assert_eq!(messages[2]["role"], "user");
        assert_eq!(messages[2]["content"][0]["tool_use_id"], "call_1");
    }

    #[test]
    fn openai_gets_tool_calls_with_their_arguments_as_text() {
        let messages = openai_messages(&conversation());

        assert_eq!(messages[1]["content"], Value::Null);
        assert_eq!(
            messages[1]["tool_calls"][0]["function"]["arguments"],
            r#"{"status":"draft"}"#
        );
        assert_eq!(messages[2]["role"], "tool");
        assert_eq!(messages[2]["tool_call_id"], "call_1");
    }
}
