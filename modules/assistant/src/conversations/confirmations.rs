//! The person's answer to the changes the assistant wants to make: approved, they run as the
//! person and the assistant goes on; declined, the assistant is told so and answers.

use laravel::config::Section;
use laravel::prelude::*;
use laravel::validation::invalid;

use cms_kernel::models::User;

use super::{answer, own, throttle};
use crate::AssistantConfig;
use crate::agent::{self, Here, View};
use crate::models::AssistantConversation;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmationInput {
    pub approve: bool,
    #[serde(default)]
    #[validate(max_length(2000))]
    pub path: String,
    #[serde(default)]
    #[validate(max_length(255))]
    pub page_title: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    config: Section<AssistantConfig>,
    conversation: AssistantConversation,
    Valid(input): Valid<ConfirmationInput>,
) -> laravel::Result<Json<View>> {
    let mut conversation = own(&user, conversation)?;
    if conversation.pending.0.is_empty() {
        invalid!(approve => "Nothing is waiting for your approval.");
    }
    throttle(&user, &config).await?;
    let here = Here {
        path: input.path,
        title: input.page_title,
    };

    let ran = match input.approve {
        true => agent::approve(&mut conversation, &user, &here).await,
        false => agent::decline(&mut conversation, &user, &here).await,
    };
    answer(&conversation, ran)
}
