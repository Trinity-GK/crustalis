//! Page changes, posted to every active webhook.

use laravel::event::Event;
use laravel::event::listener;
use laravel::model::{Created, Deleted, Updated};

use cms_module_pages::events::PageWentLive;
use cms_module_pages::models::{Page, PageTranslation};

use crate::delivery;

#[listener]
pub async fn webhook_page_created(event: Event<Created<Page>>) {
    delivery::page_changed("page.created", &event.model).await;
}

#[listener]
pub async fn webhook_page_updated(event: Event<Updated<Page>>) {
    delivery::page_changed("page.updated", &event.model).await;
}

#[listener]
pub async fn webhook_page_deleted(event: Event<Deleted<Page>>) {
    delivery::page_changed("page.deleted", &event.model).await;
}

#[listener]
pub async fn webhook_translation_created(event: Event<Created<PageTranslation>>) {
    translation_changed(event.model.page_id).await;
}

#[listener]
pub async fn webhook_translation_updated(event: Event<Updated<PageTranslation>>) {
    translation_changed(event.model.page_id).await;
}

#[listener]
pub async fn webhook_translation_deleted(event: Event<Deleted<PageTranslation>>) {
    translation_changed(event.model.page_id).await;
}

async fn translation_changed(page_id: u64) {
    if let Ok(Some(page)) = Page::on_site().find(page_id).await {
        delivery::page_changed("page.updated", &page).await;
    }
}

#[listener]
pub async fn webhook_page_went_live(event: Event<PageWentLive>) {
    delivery::page_changed("page.went_live", &event.page).await;
}
