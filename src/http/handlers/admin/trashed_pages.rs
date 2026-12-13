//! The page trash: restore a page, or delete it for good. Pages left in the trash are purged after
//! 30 days by the scheduler.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Page as CmsPage, PagePolicy, User};
use crate::support::audit::Entry;
use crate::support::editing;

pub const TRASH_DAYS: i64 = 30;

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PagePolicy::view_any, ()).await?;

    let pages = CmsPage::on_site()
        .filter(CmsPage::deleted_at.is_not_null())
        .order_by(CmsPage::deleted_at.desc())
        .paginate(20)
        .await?;
    // Posts and other types share the trash: each says what it is and where it lived.
    let kinds: std::collections::BTreeMap<u64, serde_json::Value> = pages
        .items()
        .iter()
        .map(|page| {
            let kind = crate::support::content_types::of(page);
            (
                page.id,
                serde_json::json!({ "type": kind.singular, "address": page.url_in("", page.address()) }),
            )
        })
        .collect();

    Ok(inertia::render(
        "admin/pages/Trash",
        props! { pages, kinds, "trashDays" => TRASH_DAYS },
    ))
}

pub async fn update(Authenticated(user): Authenticated<User>, mut page: CmsPage) -> laravel::Result<Redirect> {
    editing::untrash(&user, &mut page).await?;
    inertia::flash("toast", "Page restored.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, page: CmsPage) -> laravel::Result<Redirect> {
    user.authorize(PagePolicy::delete, &page).await?;
    laravel::abort_unless(page.is_trashed(), 404)?;

    let (id, title) = (page.id, page.title.clone());
    page.delete().await?;

    Entry::new("page.deleted", format!("Permanently deleted page “{title}”"))
        .by(user.id)
        .on("page", id)
        .record()
        .await;

    inertia::flash("toast", "Page deleted permanently.")?;

    Ok(Redirect::back())
}

/// Deletes pages that have been in the trash for longer than [`TRASH_DAYS`].
pub async fn purge() -> laravel::Result<u64> {
    let cutoff = laravel::now().minus(TRASH_DAYS.days()).timestamp();

    CmsPage::on_site()
        .filter(CmsPage::deleted_at.is_not_null() & CmsPage::deleted_at.lt(cutoff))
        .delete()
        .await
}
