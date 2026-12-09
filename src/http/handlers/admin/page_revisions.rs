//! Restoring a page revision. The current version is snapshotted first, so a restore is undoable.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::admin::pages;
use crate::models::{Page as CmsPage, PageChange, PagePolicy, PageRevision, Proposal, User};
use crate::support::audit::Entry;

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut page: CmsPage,
    Params((_, revision_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    user.authorize(PagePolicy::update, &page).await?;

    let Some(revision) = PageRevision::find(revision_id).await? else {
        laravel::abort!(404);
    };
    laravel::abort_unless(revision.page_id == page.id, 404)?;

    let slug_taken = CmsPage::on_site()
        .filter(CmsPage::slug.eq(&revision.slug) & CmsPage::id.ne(page.id))
        .exists()
        .await?;

    if user.can(PagePolicy::edits_need_approval, &page).await? {
        PageChange::propose(
            &page,
            "",
            user.id,
            Proposal {
                title: &revision.title,
                slug: if slug_taken { &page.slug } else { &revision.slug },
                excerpt: revision.excerpt.clone(),
                body: &revision.body,
            },
        )
        .await?;

        inertia::flash("toast", "Your changes were sent for approval.")?;

        return Ok(redirect!(pages::edit, &page));
    }

    PageRevision::snapshot(&page, Some(user.id)).await?;

    // Restoring content never changes publication; that stays an explicit publish/unpublish...
    update!(page {
        title: &revision.title,
        slug: if slug_taken {
            page.slug.clone()
        } else {
            revision.slug.clone()
        },
        excerpt: revision.excerpt.clone(),
        body: &revision.body,
    })
    .await?;

    Entry::new(
        "page.restored_revision",
        format!("Restored an earlier version of “{}”", page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .with(serde_json::json!({ "revision": revision.id }))
    .record()
    .await;

    inertia::flash("toast", "Earlier version restored.")?;

    Ok(redirect!(pages::edit, &page))
}
