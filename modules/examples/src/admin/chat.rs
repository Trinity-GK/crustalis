//! A staff chat room: history, live messages, who's online and who's typing.
//!
//! - History is the last 50 messages, kept in the cache so the example needs no table (a real chat
//!   would use a model). A cache lock keeps two messages sent at once from overwriting each other.
//! - A new message is broadcast right away (not queued) on the presence channel `examples.chat` with
//!   `to_others()`; the sender's page adds the message from this handler's JSON answer instead.
//! - "Is typing…" never reaches the server: browsers send it to each other as a whisper (a Pusher
//!   client event) on the same channel. See `Chat.vue`.

use laravel::cache;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::modules::examples::ExampleChatMessage;
use crate::models::User;

const KEY: &str = "examples:chat";
const KEEP: usize = 50;

#[derive(Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatMessage {
    pub id: String,
    pub user_id: u64,
    pub name: String,
    pub text: String,
    #[ts(type = "string")]
    pub sent_at: laravel::time::Timestamp,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewChatMessage {
    #[validate(required, max_length(500))]
    text: String,
}

pub async fn index() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/examples/Chat",
        props! { "messages" => history().await? },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewChatMessage>,
) -> laravel::Result<Json<ChatMessage>> {
    let message = ChatMessage {
        id: laravel::str::random(16),
        user_id: user.id,
        name: user.name.clone(),
        text: input.text.trim().to_owned(),
        sent_at: laravel::now().timestamp(),
    };

    let saved = message.clone();
    cache::lock("examples:chat:append", 5.seconds())?
        .block(3.seconds())
        .get(|| async move {
            let mut messages = history().await?;
            messages.push(saved);
            let overflow = messages.len().saturating_sub(KEEP);
            messages.drain(..overflow);

            cache::put(KEY, messages, 7.days()).await
        })
        .await?;

    // The message is saved either way, so a WebSocket hiccup is reported rather than failing the send:
    // the others see it on their next page load.
    let broadcast = laravel::broadcast::event(ExampleChatMessage {
        message: message.clone(),
    })
    .to_others()
    .await;
    if let Err(error) = broadcast {
        laravel::report(error);
    }

    Ok(Json(message))
}

async fn history() -> laravel::Result<Vec<ChatMessage>> {
    Ok(cache::get(KEY).await?.unwrap_or_default())
}
