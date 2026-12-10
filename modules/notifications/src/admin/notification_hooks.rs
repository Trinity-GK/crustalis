//! Someone's own chat or webhook address for notifications (see `crate::chat`).

use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use cms_kernel::models::User;
use cms_kernel::support::public_urls::PublicHttpsUrl;

use crate::models::NotificationHook;

#[laravel::input]
#[validate(authenticated)]
pub struct HookInput {
    #[validate(bail, required, max_length(2048), PublicHttpsUrl)]
    address: String,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<HookInput>,
) -> laravel::Result<Redirect> {
    let address = input.address.trim();
    let host = url::Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default();

    match NotificationHook::of(user.id).await? {
        Some(mut hook) => {
            update!(hook {
                url: address,
                host: host,
                last_status: None::<String>,
                last_delivered_at: None::<laravel::time::Timestamp>,
            })
            .await?;
        }
        None => {
            create!(NotificationHook {
                user_id: user.id,
                url: address,
                host: host,
            })
            .await?;
        }
    }

    inertia::flash("toast", "Chat address saved. Tick the notices it should get.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    NotificationHook::query()
        .filter(NotificationHook::user_id.eq(user.id))
        .delete()
        .await?;

    inertia::flash("toast", "Chat address removed.")?;

    Ok(Redirect::back())
}
