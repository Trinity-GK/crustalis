//! Events: a message is broadcast to the other staff on this page (private channel), or to every
//! visitor of the public `/examples` page (public channel). The browser side is `useRealtime` and
//! `usePublicRealtime`.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::User;
use crate::modules::examples::{ANNOUNCE, ExampleAnnouncement, ExampleMessage};

#[laravel::input]
#[validate(authenticated)]
pub struct NewMessage {
    #[validate(required, max_length(200))]
    text: String,

    /// Send it to the public site instead of to staff.
    #[serde(default)]
    everyone: bool,
}

pub async fn index() -> Page {
    inertia::render("admin/examples/Events", props! {})
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewMessage>,
) -> laravel::Result<Redirect> {
    // A module permission is checked like the core's.
    if input.everyone && !user.can_do(ANNOUNCE).await? {
        invalid!(everyone => "You may not send announcements to the public site.");
    }

    if input.everyone {
        ExampleAnnouncement { text: input.text }.dispatch().await?;
    } else {
        // Leave out the sender's tab: their page adds the message itself, without waiting.
        laravel::broadcast::event(ExampleMessage {
            from: user.name.clone(),
            text: input.text,
        })
        .to_others()
        .await?;
    }

    inertia::flash("toast", "Message sent.")?;

    Ok(redirect!(index))
}
