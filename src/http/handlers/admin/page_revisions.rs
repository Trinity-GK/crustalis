//! Restoring a page revision, of the original or of a translation. The current version is
//! snapshotted first, so a restore is undoable.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::admin::pages;
use crate::models::{
    Page as CmsPage, PageChange, PagePolicy, PageRevision, PageTranslation, Proposal, TranslationText, User,
};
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
    pages::refuse_unapprovable(&user, &page).await?;
    if !revision.locale.is_empty() {
        return restore_translation(&user, &page, revision).await;
    }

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
                fields: None,
                module_fields: revision.module_fields.clone(),
            },
        )
        .await?;

        inertia::flash("toast", "Your changes were sent for approval.")?;

        return Ok(pages::editor(&page));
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
    // Revisions from before fields were kept have none to bring back.
    if let Some(fields) = &revision.fields {
        update!(page {
            fields: (fields != "{}").then(|| fields.clone()),
        })
        .await?;
    }
    if let Some(module_fields) = &revision.module_fields {
        crate::modules::page_fields::restore(page.id, module_fields, true).await?;
    }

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

    Ok(pages::editor(&page))
}

/// A translation's revision goes back into that translation, through approval when edits need it.
async fn restore_translation(user: &User, page: &CmsPage, revision: PageRevision) -> laravel::Result<Redirect> {
    let locale = revision.locale.clone();
    let slug_taken = PageTranslation::query()
        .filter(
            PageTranslation::site_id.eq(page.site_id)
                & PageTranslation::locale.eq(&locale)
                & PageTranslation::slug.eq(&revision.slug)
                & PageTranslation::page_id.ne(page.id),
        )
        .exists()
        .await?;
    let current = PageTranslation::query()
        .filter(PageTranslation::page_id.eq(page.id) & PageTranslation::locale.eq(&locale))
        .first()
        .await?;
    let slug = match (slug_taken, &current) {
        (true, Some(current)) => current.slug.clone(),
        (true, None) => page.slug.clone(),
        (false, _) => revision.slug.clone(),
    };

    if user.can(PagePolicy::edits_need_approval, page).await? {
        PageChange::propose(
            page,
            &locale,
            user.id,
            Proposal {
                title: &revision.title,
                slug: &slug,
                excerpt: revision.excerpt.clone(),
                body: &revision.body,
                fields: revision.fields.clone(),
                module_fields: None,
            },
        )
        .await?;
        inertia::flash("toast", "Your changes were sent for approval.")?;

        return Ok(pages::editor(page));
    }

    let fields = match &revision.fields {
        Some(fields) => (fields != "{}").then(|| fields.clone()),
        None => current.and_then(|translation| translation.fields),
    };
    PageTranslation::save(
        page,
        &locale,
        TranslationText {
            title: &revision.title,
            slug: &slug,
            excerpt: revision.excerpt.clone(),
            body: &revision.body,
            fields,
        },
        Some(user.id),
    )
    .await?;

    Entry::new(
        "page.restored_revision",
        format!("Restored an earlier version of “{}”", page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .with(serde_json::json!({ "revision": revision.id, "locale": locale }))
    .record()
    .await;
    inertia::flash("toast", "Earlier version restored.")?;

    Ok(pages::editor(page))
}
