//! An assistant on every admin page. Staff ask in their own words ("translate this page into
//! Japanese", "which drafts haven't been touched in a month?") and it does the work with the same
//! tools the MCP server offers (`cms_kernel::tools`), called in-process as that person, so the same
//! permissions, publishing rules, approvals and audit entries apply. It runs on the provider set up
//! for the ai module (Anthropic, OpenAI or a compatible service such as Ollama) under the same
//! monthly budget. Nothing changes until the person approves it: a step that would change the site
//! waits in the panel with Approve and Decline. Staff with `assistant.manage` save workflows,
//! instructions anyone with `assistant.use` starts from the panel.
//! Off with `ASSISTANT_ENABLED=false`, removed with `npm run module:remove assistant`.

pub mod admin;
pub mod agent;
pub mod conversations;
pub mod models;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::console::{Console, command};
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{AccountHooks, Extensions, Module, SectionFuture, Setting, Task};
use cms_kernel::support::i18n::Bundle;
use cms_kernel::support::sites::Scoped;
use cms_module_ai::provider::Provider;

use crate::models::{AssistantConversation, AssistantWorkflow};

pub static MODULE: Assistant = Assistant;

pub struct Assistant;

/// Staff need this to use the assistant; admins hold it already. Each request costs money, so it's
/// granted on purpose, in Admin → Roles.
pub const USE: Permission = Permission::Module("assistant.use");
/// Staff need this to add, change and remove the site's workflows.
pub const MANAGE: Permission = Permission::Module("assistant.manage");

/// Staff change these under Admin → Settings → Assistant.
const SETTINGS: &[Setting] = &[
    Setting::long_text("instructions", "Instructions for the assistant").help(
        "Added to every request: the site's tone of voice, names to use, what to leave alone. The assistant still can't do more than the person may.",
    ),
    Setting::number("steps", "Steps per request", 1, 40, "12")
        .help("The most tools the assistant calls before it stops and reports back. Each step is a request to the provider."),
];

#[derive(Debug, Clone, Section)]
pub struct AssistantConfig {
    /// Whether the assistant is offered at all.
    #[env("ASSISTANT_ENABLED", default = true)]
    pub enabled: bool,
    /// Messages each person may send per minute.
    #[env("ASSISTANT_PER_MINUTE", default = 10)]
    pub per_minute: u32,
    /// Days a conversation is kept after its last message.
    #[env("ASSISTANT_RETENTION_DAYS", default = 30)]
    pub retention_days: i64,
}

pub fn config() -> AssistantConfig {
    laravel::config().section::<AssistantConfig>().clone()
}

impl Module for Assistant {
    fn name(&self) -> &'static str {
        "assistant"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<AssistantConfig>().enabled
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if !role.serves_admin() {
            return;
        }
        let guards = (
            Authenticate,
            require_permission(Permission::AdminAccess),
            require_verified_email,
            require_staff_two_factor,
        );

        route
            .prefix("/admin/assistant/conversations")
            .middleware((guards.clone(), require_permission(USE)))
            .group(|route| {
                route.post("/", conversations::store);
                route.get("/{assistant_conversation}", conversations::show);
                route.delete("/{assistant_conversation}", conversations::destroy);
                route.post("/{assistant_conversation}/messages", conversations::messages::store);
                route.post(
                    "/{assistant_conversation}/confirmations",
                    conversations::confirmations::store,
                );
            });

        route
            .prefix("/admin/assistant")
            .middleware((guards, require_permission(MANAGE)))
            .group(|route| {
                route.get("/workflows", admin::workflows::index);
                route.get("/workflows/create", admin::workflows::create);
                route
                    .post("/workflows", admin::workflows::store)
                    .middleware(cms_kernel::http::precognition::precognitive);
                route.get("/workflows/{assistant_workflow}/edit", admin::workflows::edit);
                route
                    .put("/workflows/{assistant_workflow}", admin::workflows::update)
                    .middleware(cms_kernel::http::precognition::precognitive);
                route.delete("/workflows/{assistant_workflow}", admin::workflows::destroy);
            });
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[
            (USE, "Use the assistant on admin pages"),
            (MANAGE, "Manage the assistant's workflows"),
        ]
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn site_scoped(&self) -> &'static [Scoped] {
        &[
            Scoped::Site("assistant_workflow", "assistant_workflows"),
            Scoped::Site("assistant_conversation", "assistant_conversations"),
        ]
    }

    /// Tells the sidebar (resources/js/admin/nav.ts) whether to list the workflows.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": config().enabled })),
            Bundle::Site => None,
        }
    }

    /// The top bar's assistant (resources/js/admin/HeaderItem.vue), for staff with `assistant.use`
    /// once a provider is set up, with the site's workflows to start from.
    fn props_for<'a>(&'a self, bundle: Bundle, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            if bundle != Bundle::Admin
                || !user.can_do(Permission::AdminAccess).await?
                || !user.can_do(USE).await?
                || Provider::current().await?.is_none()
            {
                return Ok(None);
            }
            let workflows = AssistantWorkflow::on_site()
                .order_by(AssistantWorkflow::name)
                .get()
                .await?;

            Ok(Some(json!({
                "ready": true,
                "workflows": workflows
                    .iter()
                    .map(|workflow| json!({ "id": workflow.id, "name": workflow.name }))
                    .collect::<Vec<_>>(),
            })))
        })
    }
}

impl AccountHooks for Assistant {
    /// What the person asked the assistant, and what it answered.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let conversations = AssistantConversation::query()
                .filter(AssistantConversation::user_id.eq(user.id))
                .order_by(AssistantConversation::id)
                .get()
                .await?;
            if conversations.is_empty() {
                return Ok(None);
            }
            Ok(Some(json!(
                conversations
                    .iter()
                    .map(|conversation| json!({
                        "title": conversation.title,
                        "turns": conversation.turns.0,
                        "created_at": conversation.created_at,
                        "updated_at": conversation.updated_at,
                    }))
                    .collect::<Vec<_>>()
            )))
        })
    }

    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            AssistantConversation::query()
                .filter(AssistantConversation::user_id.eq(user.id))
                .delete()
                .await?;
            Ok(())
        })
    }
}

/// Deletes conversations with no message for `ASSISTANT_RETENTION_DAYS` (scheduled with the
/// kernel's `cms:prune` times, at `SCHEDULE_PRUNE`).
#[command("assistant:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let deleted = AssistantConversation::prune(config().retention_days).await?;

    console.info(format!("Deleted {deleted} old assistant conversation(s)."));

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let times = config.section::<ScheduleConfig>();
    if config.section::<AssistantConfig>().enabled
        && let Some(expression) = ScheduleConfig::when(&times.prune)
    {
        schedule
            .command("assistant:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
