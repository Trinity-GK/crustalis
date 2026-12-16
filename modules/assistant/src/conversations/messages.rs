//! A further message in a conversation. Changes still waiting for approval are declined: the
//! person moved on.

use laravel::config::Section;
use laravel::prelude::*;

use cms_kernel::models::User;

use super::{MessageInput, answer, own, throttle};
use crate::AssistantConfig;
use crate::agent::{self, View};
use crate::models::AssistantConversation;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    config: Section<AssistantConfig>,
    conversation: AssistantConversation,
    Valid(input): Valid<MessageInput>,
) -> laravel::Result<Json<View>> {
    let mut conversation = own(&user, conversation)?;
    throttle(&user, &config).await?;
    let text = input.text().await?;

    let ran = agent::ask(&mut conversation, &user, &input.here(), text).await;
    answer(&conversation, ran)
}
