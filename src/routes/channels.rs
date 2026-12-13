//! Who may listen to which broadcast channel. Echo asks at `POST /broadcasting/auth` before it
//! subscribes to a private or presence channel; anything not registered here is refused.

use laravel::broadcast::Channels;
use laravel::prelude::*;

use crate::models::{Permission, User};

pub fn routes(channel: &mut Channels, modules: &[&'static dyn crate::modules::Module]) {
    channel.private("staff", staff);

    crate::modules::channels(channel, modules);
}

/// Content changes, for the admin panel's live lists. Like the panel itself, staff channels wait
/// until 2FA is set up when it's required.
async fn staff(user: Authenticated<User>) -> laravel::Result<bool> {
    is_staff(&user).await
}

pub async fn is_staff(user: &User) -> laravel::Result<bool> {
    Ok(user.can_do(Permission::AdminAccess).await? && !user.owes_two_factor().await?)
}
