//! The assistant's loop: ask the model, run the tools it calls as the person, give it their
//! outcomes, and ask again, until it answers, reaches the step limit, or wants to change something.
//! A turn whose calls would change the site waits in `pending` until the person approves or
//! declines it (`approve`, `decline`); reading runs at once.

use laravel::config::Config;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::modules::settings;
use cms_kernel::support::{audit, settings as site_settings};
use cms_kernel::tools::{self, Effect, Tool};
use cms_module_ai::chat::{self, Call, Chat, Outcome, ToolSpec, Turn};
use cms_module_ai::provider::Failure;

use crate::models::AssistantConversation;

/// A tool's answer is cut to this many characters, so one long list can't spend the month's budget.
const MOST_RESULT_CHARS: usize = 40_000;

/// The admin page the person has open, so "this page" means something.
#[derive(Debug, Clone, Default)]
pub struct Here {
    pub path: String,
    pub title: String,
}

/// What the request did: whether something on the site changed, so the panel reloads the page.
#[derive(Debug, Default, Clone, Copy)]
pub struct Ran {
    pub changed: bool,
}

/// Adds the person's message and works until the model answers or waits for approval. Calls still
/// waiting from before are declined first: the person moved on.
pub async fn ask(
    conversation: &mut AssistantConversation,
    user: &User,
    here: &Here,
    text: String,
) -> Result<Ran, Failure> {
    if !conversation.pending.0.is_empty() {
        let calls = std::mem::take(&mut conversation.pending.0);
        conversation.turns.0.push(declined(&calls));
    }
    conversation.turns.0.push(Turn::User { text });
    work(conversation, user, here, Ran::default()).await
}

/// Runs the waiting calls, then goes on.
pub async fn approve(conversation: &mut AssistantConversation, user: &User, here: &Here) -> Result<Ran, Failure> {
    let calls = std::mem::take(&mut conversation.pending.0);
    let config = laravel::config();
    let changed = calls.iter().any(|call| changes(&config, &call.name));
    let outcomes = run(user, &config, &calls).await;
    conversation.turns.0.push(Turn::Tools { outcomes });
    work(conversation, user, here, Ran { changed }).await
}

/// Tells the model the person said no, and lets it answer.
pub async fn decline(conversation: &mut AssistantConversation, user: &User, here: &Here) -> Result<Ran, Failure> {
    let calls = std::mem::take(&mut conversation.pending.0);
    conversation.turns.0.push(declined(&calls));
    work(conversation, user, here, Ran::default()).await
}

async fn work(conversation: &mut AssistantConversation, user: &User, here: &Here, ran: Ran) -> Result<Ran, Failure> {
    let config = laravel::config();
    let offered = tools::offered(user, &config, true).await?;
    let specs: Vec<ToolSpec> = offered
        .iter()
        .map(|tool| ToolSpec {
            name: tool.name.to_owned(),
            description: tool.description.to_owned(),
            input: tool.describe()["inputSchema"].clone(),
        })
        .collect();
    let system = instructions(user, here).await?;
    let steps = settings::of("assistant".to_owned()).await?.number("steps").clamp(1, 40);

    for _ in 0..steps {
        let reply = chat::converse(&Chat {
            system: &system,
            turns: &conversation.turns.0,
            tools: &specs,
        })
        .await;
        let reply = match reply {
            Ok(reply) => reply,
            Err(failure) => {
                save(conversation).await?;
                return Err(failure);
            }
        };
        conversation.turns.0.push(reply.turn());
        if reply.calls.is_empty() {
            save(conversation).await?;
            return Ok(ran);
        }
        if reply.calls.iter().any(|call| changes(&config, &call.name)) {
            conversation.pending.0 = reply.calls;
            save(conversation).await?;
            return Ok(ran);
        }
        let outcomes = run(user, &config, &reply.calls).await;
        conversation.turns.0.push(Turn::Tools { outcomes });
    }

    conversation.turns.0.push(Turn::Assistant {
        text: format!("I stopped after {steps} steps. Say “go on” and I’ll continue."),
        calls: Vec::new(),
    });
    save(conversation).await?;
    Ok(ran)
}

/// Runs each call as `user`, as the MCP server would, with the audit log naming the assistant.
async fn run(user: &User, config: &Config, calls: &[Call]) -> Vec<Outcome> {
    audit::via("Assistant");
    let mut outcomes = Vec::with_capacity(calls.len());
    for call in calls {
        let (text, failed) = match tools::call(user, config, true, &call.name, call.arguments.clone()).await {
            Ok(value) => (serde_json::to_string(&value).unwrap_or_default(), false),
            Err(message) => (message, true),
        };
        outcomes.push(Outcome {
            id: call.id.clone(),
            text: cut(text),
            failed,
        });
    }
    outcomes
}

fn declined(calls: &[Call]) -> Turn {
    Turn::Tools {
        outcomes: calls
            .iter()
            .map(|call| Outcome {
                id: call.id.clone(),
                text: "Not run: the person declined these changes. Don't try them again unless they ask.".to_owned(),
                failed: true,
            })
            .collect(),
    }
}

fn cut(mut text: String) -> String {
    if text.len() > MOST_RESULT_CHARS {
        let mut end = MOST_RESULT_CHARS;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str(" … (cut short: ask for fewer, or narrow the search)");
    }
    text
}

fn find(config: &Config, name: &str) -> Option<&'static Tool> {
    tools::all(config).into_iter().find(|tool| tool.name == name)
}

/// Whether the tool `name` changes the site. One the model made up changes nothing: it fails.
fn changes(config: &Config, name: &str) -> bool {
    find(config, name).is_some_and(Tool::writes)
}

/// Writes both columns as they are now. The turns were changed in place, so `update!` would see
/// nothing different from the model and write nothing.
async fn save(conversation: &mut AssistantConversation) -> laravel::Result<()> {
    let values = laravel::db::values! {
        turns: serde_json::to_string(&conversation.turns.0)?,
        pending: serde_json::to_string(&conversation.pending.0)?,
    };
    conversation.update_values(values).await
}

async fn instructions(user: &User, here: &Here) -> laravel::Result<String> {
    let site = site_settings::current().await?;
    let own = settings::of("assistant".to_owned())
        .await?
        .text("instructions")
        .trim()
        .to_owned();
    let mut text = format!(
        "You're the assistant in the admin panel of {site}, working as {name}. You act through tools that do what the \
         admin screens do, with {name}'s permissions; everything you change is recorded in the audit log as done by \
         {name} through you, and goes through the same publishing rules and approvals as the admin panel. Use \
         site_overview when you need the content types, modules or what {name} may do.\n\n\
         Before a tool that changes anything runs, {name} sees it and approves or declines it, so call it directly \
         rather than asking for permission in words. Put all the changes one request needs into one turn where you \
         can, so they're approved together. Prefer drafts unless asked to publish, and trash rather than delete. \
         Write page and post bodies in Markdown.\n\n\
         Answer briefly, in the language {name} writes in, as plain text: short paragraphs, or lists with hyphens. \
         Say what you did and what's left, with the titles of what you changed.",
        site = site.site_name,
        name = user.name,
    );
    if !here.path.is_empty() {
        text.push_str(&format!(
            "\n\n{name} has the admin page {path} open{title}. \"This page\" or \"this\" means what's shown there; an \
             address such as /admin/pages/12/edit names page 12.",
            name = user.name,
            path = here.path,
            title = match here.title.trim() {
                "" => String::new(),
                title => format!(" (“{title}”)"),
            },
        ));
    }
    if !own.is_empty() {
        text.push_str(&format!("\n\nThe site's own instructions for you:\n{own}"));
    }
    Ok(text)
}

/// A message in the panel.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, rename = "AssistantMessage")]
pub enum Message {
    User {
        text: String,
    },
    Assistant {
        text: String,
    },
    /// A tool the assistant used, by its title.
    Step {
        title: String,
        failed: bool,
    },
}

/// A change waiting for the person's approval.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "AssistantChange")]
pub struct Change {
    pub title: String,
    pub tool: String,
    pub removes: bool,
    #[ts(type = "Record<string, unknown>")]
    pub arguments: Value,
}

/// The conversation as the panel shows it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "AssistantConversationView")]
pub struct View {
    pub id: u64,
    pub title: String,
    pub messages: Vec<Message>,
    pub pending: Vec<Change>,
    /// Whether this request changed the site, so the panel reloads the page behind it.
    pub changed: bool,
}

impl View {
    pub fn of(conversation: &AssistantConversation, ran: Ran) -> View {
        let config = laravel::config();
        let title = |name: &str| find(&config, name).map_or_else(|| name.to_owned(), |tool| tool.title.to_owned());
        let failed: std::collections::HashMap<&str, bool> = conversation
            .turns
            .0
            .iter()
            .filter_map(|turn| match turn {
                Turn::Tools { outcomes } => Some(outcomes),
                _ => None,
            })
            .flatten()
            .map(|outcome| (outcome.id.as_str(), outcome.failed))
            .collect();

        let mut messages = Vec::new();
        for turn in &conversation.turns.0 {
            match turn {
                Turn::User { text } => messages.push(Message::User { text: text.clone() }),
                Turn::Assistant { text, calls } => {
                    if !text.is_empty() {
                        messages.push(Message::Assistant { text: text.clone() });
                    }
                    messages.extend(calls.iter().filter_map(|call| {
                        failed.get(call.id.as_str()).map(|failed| Message::Step {
                            title: title(&call.name),
                            failed: *failed,
                        })
                    }));
                }
                Turn::Tools { .. } => {}
            }
        }
        let pending = conversation
            .pending
            .0
            .iter()
            .filter(|call| changes(&config, &call.name))
            .map(|call| Change {
                title: title(&call.name),
                tool: call.name.clone(),
                removes: find(&config, &call.name).is_some_and(|tool| tool.effect == Effect::Remove),
                arguments: call.arguments.clone(),
            })
            .collect();

        View {
            id: conversation.id,
            title: conversation.title.clone(),
            messages,
            pending,
            changed: ran.changed,
        }
    }
}
