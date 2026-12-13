//! What follows a change to a page: the content cache and live lists, nested addresses, redirects
//! from old addresses, and notices to the people concerned.

use laravel::event::{Event, listener};
use laravel::model::{Created, Deleted, Updated};

use crate::events::PageWentLive;
use crate::models::{Page, PageChange, PageRedirect, PageTranslation};
use crate::support::content_types::{self, Action};
use cms_kernel::events::ContentChanged;
use cms_kernel::notices::{self, Audience, Notice};
use cms_kernel::support::content_cache;

use crate::support::page_paths;

// --- Content changes ----------------------------------------------------------------------------

#[listener]
pub async fn page_created(_: Event<Created<Page>>) {
    content_changed().await;
}

#[listener]
pub async fn page_updated(_: Event<Updated<Page>>) {
    content_changed().await;
}

#[listener]
pub async fn page_deleted(_: Event<Deleted<Page>>) {
    content_changed().await;
}

#[listener]
pub async fn translation_created(_: Event<Created<PageTranslation>>) {
    content_changed().await;
}

#[listener]
pub async fn translation_updated(_: Event<Updated<PageTranslation>>) {
    content_changed().await;
}

#[listener]
pub async fn translation_deleted(_: Event<Deleted<PageTranslation>>) {
    content_changed().await;
}

#[listener]
pub async fn change_proposed(_: Event<Created<PageChange>>) {
    cms_kernel::emit!(ContentChanged {});
}

#[listener]
pub async fn change_resolved(_: Event<Deleted<PageChange>>) {
    cms_kernel::emit!(ContentChanged {});
}

// --- Nested addresses ----------------------------------------------------------------------------
//
// A page's path spells out its parents' slugs, so a new page, a new parent or a new slug anywhere
// above it changes it. Inside the write's transaction, like the redirects below.

#[listener(at_dispatch)]
pub async fn path_on_page_created(_: Event<Created<Page>>) -> laravel::Result<()> {
    page_paths::rebuild().await
}

#[listener(at_dispatch)]
pub async fn path_on_page_updated(event: Event<Updated<Page>>) -> laravel::Result<()> {
    if event.changes.has(Page::slug) || event.changes.has(Page::parent_id) {
        page_paths::rebuild().await?;
    }

    Ok(())
}

#[listener(at_dispatch)]
pub async fn path_on_page_deleted(_: Event<Deleted<Page>>) -> laravel::Result<()> {
    page_paths::rebuild().await
}

#[listener(at_dispatch)]
pub async fn path_on_translation_created(_: Event<Created<PageTranslation>>) -> laravel::Result<()> {
    page_paths::rebuild().await
}

#[listener(at_dispatch)]
pub async fn path_on_translation_updated(event: Event<Updated<PageTranslation>>) -> laravel::Result<()> {
    if event.changes.has(PageTranslation::slug) {
        page_paths::rebuild().await?;
    }

    Ok(())
}

#[listener(at_dispatch)]
pub async fn path_on_translation_deleted(_: Event<Deleted<PageTranslation>>) -> laravel::Result<()> {
    page_paths::rebuild().await
}

// --- Old addresses ------------------------------------------------------------------------------
//
// Whatever changed the slug (a save, an approval, restoring a revision), the old address keeps
// working. These run inside the write's transaction, so a rolled-back save leaves no redirect.

#[listener(at_dispatch)]
pub async fn remember_page_slug(event: Event<Updated<Page>>) -> laravel::Result<()> {
    if event.changes.has(Page::slug) {
        let old: &str = event.changes.old(Page::slug);
        PageRedirect::remember(event.model.site_id, event.model.id, "", old, &event.model.slug).await?;
    }

    Ok(())
}

#[listener(at_dispatch)]
pub async fn remember_translation_slug(event: Event<Updated<PageTranslation>>) -> laravel::Result<()> {
    if event.changes.has(PageTranslation::slug) {
        let old: &str = event.changes.old(PageTranslation::slug);
        let model = &event.model;
        PageRedirect::remember(model.site_id, model.page_id, &model.locale, old, &model.slug).await?;
    }

    Ok(())
}

async fn content_changed() {
    if let Err(error) = content_cache::changed().await {
        laravel::report(error);
    }

    cms_kernel::emit!(ContentChanged {});
}

// --- Notices -------------------------------------------------------------------------------------
//
// What people hear about through the notifications module (the kernel's src/notices.rs). Without it these go
// nowhere.

#[listener]
pub async fn notice_change_proposed(event: Event<Created<PageChange>>) {
    let change = &event.model;
    let Ok(Some(page)) = Page::on_site().find(change.page_id).await else {
        return;
    };
    let kind = content_types::of(&page);

    notices::send(
        Notice::new(
            notices::CHANGE_PROPOSED,
            Audience::Permission(kind.permission(Action::Publish)),
            "A change to “:title” waits for review",
        )
        .with("title", &change.title)
        .link(edit_url(&page))
        .by(change.user_id),
    )
    .await;
}

#[listener]
pub async fn notice_page_went_live(event: Event<PageWentLive>) {
    let page = &event.page;
    let Some(author) = page.author_id else {
        return;
    };

    notices::send(
        Notice::new(
            notices::WENT_LIVE,
            Audience::User(author),
            "“:title” went live as scheduled",
        )
        .with("title", &page.title)
        .link(edit_url(page)),
    )
    .await;
}

/// Where staff edit `page` in the admin.
pub(crate) fn edit_url(page: &Page) -> String {
    match content_types::of(page).key {
        "page" => format!("/admin/pages/{}/edit", page.id),
        key => format!("/admin/content/{key}/{}/edit", page.id),
    }
}
