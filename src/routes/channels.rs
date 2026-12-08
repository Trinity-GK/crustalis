//! Who may listen to which broadcast channel. Echo asks at `POST /broadcasting/auth` before it
//! subscribes to a private or presence channel; anything not registered here is refused.

use laravel::broadcast::{Channels, Member};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Page, PagePolicy, Permission, User};

pub fn routes(channel: &mut Channels) {
    channel.private("staff", staff);
    channel.presence("pages.{page}", page_editors);

    // The example pages (`EXAMPLES_ENABLED`). `announcements` is public, so it needs no entry.
    channel.private("examples", staff);
    channel.presence("examples.lobby", lobby);
    channel.presence("examples.chat", lobby);
}

/// Content changes, for the admin panel's live lists. Like the panel itself, staff channels wait
/// until 2FA is set up when it's required.
async fn staff(user: Authenticated<User>) -> laravel::Result<bool> {
    is_staff(&user).await
}

async fn is_staff(user: &User) -> laravel::Result<bool> {
    Ok(user.can_do(Permission::AdminAccess).await? && !user.owes_two_factor().await?)
}

/// Staff on the presence or chat example.
async fn lobby(user: Authenticated<User>) -> laravel::Result<Option<Member>> {
    if !is_staff(&user).await? {
        return Ok(None);
    }

    Ok(Some(Member::new(
        user.id.to_string(),
        json!({ "id": user.id, "name": user.name }),
    )?))
}

/// Who else has this page's editor open. Members see each other's name only.
async fn page_editors(page: Page, user: Authenticated<User>) -> laravel::Result<Option<Member>> {
    if !user.can(PagePolicy::update, &page).await? || user.owes_two_factor().await? {
        return Ok(None);
    }

    Ok(Some(Member::new(
        user.id.to_string(),
        json!({ "id": user.id, "name": user.name }),
    )?))
}
