//! A suggestion for one field of the page being edited, from what the editor's form holds now.
//! Nothing is saved: the editor puts it in the form and saves the page as always.

use laravel::config::Section;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_module_pages::models::{Page, PagePolicy};

use crate::AiConfig;
use crate::provider::{self, Failure, Prompt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "AiAction")]
pub enum Action {
    SearchDescription,
    Headline,
    Summary,
    Shorter,
    Simpler,
    Proofread,
}

impl Action {
    /// The editor's form field the suggestion replaces.
    fn field(self) -> &'static str {
        match self {
            Action::SearchDescription => "seo_description",
            Action::Headline => "title",
            Action::Summary => "excerpt",
            Action::Shorter | Action::Simpler | Action::Proofread => "body",
        }
    }

    fn instruction(self) -> &'static str {
        match self {
            Action::SearchDescription => {
                "Write a search description for the page: one or two sentences, at most 155 characters, that tell \
                 a searcher what they'll find and make them want to open it."
            }
            Action::Headline => {
                "Write a clear, specific headline for the page, at most 70 characters, with no full stop."
            }
            Action::Summary => "Write a summary of the page in two or three sentences, at most 400 characters.",
            Action::Shorter => {
                "Make the page's body about a third shorter. Keep every fact, the Markdown formatting and any \
                 fenced blocks (```) exactly as they are."
            }
            Action::Simpler => {
                "Rewrite the page's body in plainer words and shorter sentences for a general reader. Keep every \
                 fact, the Markdown formatting and any fenced blocks (```) exactly as they are."
            }
            Action::Proofread => {
                "Fix the spelling, grammar and punctuation of the page's body and change nothing else. Keep the \
                 Markdown formatting and any fenced blocks (```) exactly as they are."
            }
        }
    }

    /// The audit log's words for it.
    fn noun(self) -> &'static str {
        match self {
            Action::SearchDescription => "a search description",
            Action::Headline => "a headline",
            Action::Summary => "a summary",
            Action::Shorter => "a shorter text",
            Action::Simpler => "a plainer text",
            Action::Proofread => "a proofread text",
        }
    }

    /// Short texts go to the quicker model.
    fn quick(self) -> bool {
        matches!(self, Action::SearchDescription | Action::Headline | Action::Summary)
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct SuggestionInput {
    pub page_id: u64,
    pub action: Action,
    #[serde(default)]
    #[validate(max_length(255))]
    pub title: String,
    #[serde(default)]
    #[validate(max_length(100000))]
    pub body: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "AiSuggestion")]
pub struct Suggestion {
    /// The form field it's for: `seo_description`, `title`, `excerpt` or `body`.
    pub field: String,
    pub text: String,
    /// Tokens used this month after it, and the month's limit (0 for none).
    pub used: i64,
    pub limit: i64,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    config: Section<AiConfig>,
    Valid(input): Valid<SuggestionInput>,
) -> laravel::Result<Json<Suggestion>> {
    let Some(page) = Page::on_site().filter(Page::id.eq(input.page_id)).first().await? else {
        laravel::abort!(404);
    };
    laravel::abort_unless(user.can(PagePolicy::update, &page).await?, 403)?;
    rate_limit::attempt(&format!("ai:{}", user.id), Limit::per_minute(config.per_minute.max(1))).await??;
    if input.body.trim().is_empty() && input.title.trim().is_empty() {
        invalid!(action => "Write something first.");
    }

    let prompt = Prompt {
        system: format!(
            "You help an editor improve a page on their website. {} Write in the language the page is written \
             in. Use only what the page says: add no facts, names or numbers. Reply with the new text alone, \
             with nothing before or after it and no quotation marks around it.",
            input.action.instruction()
        ),
        text: format!("Title: {}\n\nBody:\n{}", input.title.trim(), input.body.trim()),
        quick: input.action.quick(),
    };

    let answer = match provider::complete(&prompt).await {
        Ok(answer) => answer,
        Err(Failure::NotSetUp) => laravel::abort!(404),
        Err(Failure::OverBudget) => {
            invalid!(action => "This month’s AI budget is used up. An admin can raise it under Settings → AI.")
        }
        Err(Failure::Refused) => invalid!(action => "The AI declined this one. Edit the text, or try another action."),
        Err(Failure::Unavailable(detail)) => {
            tracing::warn!(%detail, "the AI provider failed");
            invalid!(action => "The AI service didn’t answer. Try again in a minute.");
        }
        Err(Failure::Other(error)) => return Err(error),
    };

    // Which page and what was asked for, never the text.
    Entry::new(
        "ai.suggested",
        format!("Asked the AI for {} for “{}”", input.action.noun(), page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .record()
    .await;

    let (used, limit) = crate::usage::this_month().await?;

    Ok(Json(Suggestion {
        field: input.action.field().to_owned(),
        text: answer.text,
        used,
        limit,
    }))
}
