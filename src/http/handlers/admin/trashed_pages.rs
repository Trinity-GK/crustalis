//! The page trash: restore a page, or delete it for good. Pages left in the trash are purged after
//! 30 days by the scheduler.

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{Page as CmsPage, PagePolicy, User};
use crate::support::audit::Entry;

pub const TRASH_DAYS: i64 = 30;

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PagePolicy::view_any, ()).await?;

    let pages = CmsPage::on_site()
        .filter(CmsPage::deleted_at.is_not_null())
        .order_by(CmsPage::deleted_at.desc())
        .paginate(20)
        .await?;

    Ok(inertia::render(
        "admin/pages/Trash",
        props! { pages, "trashDays" => TRASH_DAYS },
    ))
}

pub async fn update(Authenticated(user): Authenticated<User>, mut page: CmsPage) -> laravel::Result<Redirect> {
    user.authorize(PagePolicy::delete, &page).await?;
    laravel::abort_unless(page.is_trashed(), 404)?;

    update!(page {
        deleted_at: None::<Timestamp>
    })
    .await?;

    Entry::new(
        "page.restored",
        format!("Restored page “{}” from the trash", page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .record()
    .await;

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
