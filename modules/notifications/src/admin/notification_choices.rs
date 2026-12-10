//! Saving someone's choices: which kinds of notice they get in the app and by email.

use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Map, Value};

use cms_kernel::models::User;
use cms_kernel::notices::{self, Channel};

use crate::models::NotificationChoice;

#[laravel::input]
#[validate(authenticated)]
pub struct Choices {
    /// By kind key, `{ "in_app": bool, "mail": bool }`. Kinds left out keep their current choice.
    #[serde(default)]
    choices: Map<String, Value>,
    /// One email a day instead of one per notice; left out keeps the current choice.
    digest: Option<bool>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Choices>,
) -> laravel::Result<Redirect> {
    for (key, choice) in input.choices {
        // Unknown kinds are ignored, so nothing but declared keys is stored.
        let Some(kind) = notices::kind(&key) else {
            continue;
        };
        for channel in Channel::ALL {
            let Some(enabled) = choice.get(channel.key()).and_then(Value::as_bool) else {
                continue;
            };
            if kind.required.contains(&channel) {
                continue;
            }
            save(&user, kind.key, channel, enabled).await?;
        }
    }

    if let Some(digest) = input.digest {
        save(&user, crate::DIGEST, Channel::Mail, digest).await?;
    }

    inertia::flash("toast", "Notification settings saved.")?;

    Ok(Redirect::back())
}

async fn save(user: &User, kind: &str, channel: Channel, enabled: bool) -> laravel::Result<()> {
    let existing = NotificationChoice::query()
        .filter(NotificationChoice::user_id.eq(user.id))
        .filter(NotificationChoice::kind.eq(kind))
        .filter(NotificationChoice::channel.eq(channel.key()))
        .first()
        .await?;

    match existing {
        Some(mut choice) if choice.enabled != enabled => {
            update!(choice { enabled: enabled }).await?;
        }
        Some(_) => {}
        None => {
            create!(NotificationChoice {
                user_id: user.id,
                kind: kind,
                channel: channel.key(),
                enabled: enabled,
            })
            .await?;
        }
    }

    Ok(())
}
