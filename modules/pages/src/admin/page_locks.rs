//! The editor's soft lock (`models::PageLock`): claimed and renewed by the open editor, taken over
//! on request, and let go when the editor closes. Returns JSON for the editor's heartbeat.

use laravel::prelude::*;

use crate::models::{LockClaim, Page, PageLock, PagePolicy};
use cms_kernel::events::PageLockTaken;
use cms_kernel::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ClaimInput {
    #[serde(default)]
    take_over: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Valid(input): Valid<ClaimInput>,
) -> laravel::Result<Json<LockClaim>> {
    user.authorize(PagePolicy::update, &page).await?;

    let previous = PageLock::other_holder(&page, &user).await?;
    let claim = PageLock::claim(&page, &user, input.take_over).await?;

    if claim.held
        && let Some(previous) = previous
    {
        cms_kernel::emit!(PageLockTaken {
            page_id: page.id,
            from: previous.id,
            by: user.name.clone()
        });
    }

    Ok(Json(claim))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, page: Page) -> laravel::Result<Json<LockClaim>> {
    user.authorize(PagePolicy::update, &page).await?;
    PageLock::release(&page, &user).await?;

    Ok(Json(LockClaim {
        held: false,
        holder: None,
    }))
}
