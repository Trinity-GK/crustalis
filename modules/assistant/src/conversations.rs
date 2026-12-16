//! The person's conversations with the assistant (`assistant.use`), as JSON for the panel in the
//! admin's top bar. Each belongs to the person who started it; nobody else can open it.

pub mod confirmations;
pub mod messages;

use laravel::config::Section;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use cms_kernel::models::User;
use cms_module_ai::provider::Failure;

use crate::AssistantConfig;
use crate::agent::{self, Here, Ran, View};
use crate::models::{AssistantConversation, AssistantWorkflow};

/// A message for the assistant: words, or a workflow to start, and the admin page it was sent from.
#[laravel::input]
#[validate(authenticated)]
pub struct MessageInput {
    #[serde(default)]
    #[validate(max_length(10000))]
    pub text: String,
    pub workflow_id: Option<u64>,
    #[serde(default)]
    #[validate(max_length(2000))]
    pub path: String,
    #[serde(default)]
    #[validate(max_length(255))]
    pub page_title: String,
}

impl MessageInput {
    fn here(&self) -> Here {
        Here {
            path: self.path.clone(),
            title: self.page_title.clone(),
        }
    }

    /// What the model is told: the words, or the workflow's instructions.
    async fn text(&self) -> laravel::Result<String> {
        if let Some(id) = self.workflow_id {
            let Some(workflow) = AssistantWorkflow::on_site()
                .filter(AssistantWorkflow::id.eq(id))
                .first()
                .await?
            else {
                invalid!(workflow_id => "That workflow doesn't exist any more.");
            };
            return Ok(format!(
                "Run the workflow “{}”:\n\n{}",
                workflow.name, workflow.instructions
            ));
        }
        match self.text.trim() {
            "" => invalid!(text => "Write something first."),
            text => Ok(text.to_owned()),
        }
    }
}

/// Starts a conversation with its first message.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    config: Section<AssistantConfig>,
    Valid(input): Valid<MessageInput>,
) -> laravel::Result<Json<View>> {
    throttle(&user, &config).await?;
    let text = input.text().await?;
    let mut conversation = laravel::model::create!(AssistantConversation {
        user_id: user.id,
        title: title(&text),
        turns: laravel::db::Json(Vec::new()),
        pending: laravel::db::Json(Vec::new()),
    })
    .await?;

    let ran = agent::ask(&mut conversation, &user, &input.here(), text).await;
    answer(&conversation, ran)
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    conversation: AssistantConversation,
) -> laravel::Result<Json<View>> {
    let conversation = own(&user, conversation)?;
    Ok(Json(View::of(&conversation, Ran::default())))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    conversation: AssistantConversation,
) -> laravel::Result<Response> {
    own(&user, conversation)?.delete().await?;
    Ok(().with_status(204))
}

/// The conversation, if it's the person's; anyone else's doesn't exist for them.
fn own(user: &User, conversation: AssistantConversation) -> laravel::Result<AssistantConversation> {
    laravel::abort_unless(conversation.user_id == user.id, 404)?;
    Ok(conversation)
}

async fn throttle(user: &User, config: &AssistantConfig) -> laravel::Result<()> {
    rate_limit::attempt(
        &format!("assistant:{}", user.id),
        Limit::per_minute(config.per_minute.max(1)),
    )
    .await??;
    Ok(())
}

/// The first line of the first message, short enough for a list.
fn title(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default().trim();
    match line.char_indices().nth(80) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line.to_owned(),
    }
}

/// The conversation after a request, or why the provider gave no answer. The conversation keeps
/// the person's message either way, so they can try again.
fn answer(conversation: &AssistantConversation, ran: Result<Ran, Failure>) -> laravel::Result<Json<View>> {
    match ran {
        Ok(ran) => Ok(Json(View::of(conversation, ran))),
        Err(Failure::NotSetUp) => laravel::abort!(404),
        Err(Failure::OverBudget) => {
            invalid!(text => "This month’s AI budget is used up. An admin can raise it under Settings → AI.")
        }
        Err(Failure::Refused) => invalid!(text => "The AI declined this one. Try asking another way."),
        Err(Failure::Unavailable(detail)) => {
            tracing::warn!(%detail, "the AI provider failed");
            invalid!(text => "The AI service didn’t answer. Try again in a minute.");
        }
        Err(Failure::Other(error)) => Err(error),
    }
}
