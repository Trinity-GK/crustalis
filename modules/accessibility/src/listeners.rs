//! A page is checked again whenever it's saved or goes live, so a fix clears it straight away.

use laravel::event::{Event, listener};
use laravel::model::{Created, Updated};

use cms_module_pages::events::PageWentLive;
use cms_module_pages::models::{Page, PageTranslation};

#[listener]
pub async fn accessibility_page_created(event: Event<Created<Page>>) {
    recheck(&event.model).await;
}

#[listener]
pub async fn accessibility_page_updated(event: Event<Updated<Page>>) {
    recheck(&event.model).await;
}

#[listener]
pub async fn accessibility_page_went_live(event: Event<PageWentLive>) {
    recheck(&event.page).await;
}

#[listener]
pub async fn accessibility_translation_created(event: Event<Created<PageTranslation>>) {
    recheck_translated(&event.model).await;
}

#[listener]
pub async fn accessibility_translation_updated(event: Event<Updated<PageTranslation>>) {
    recheck_translated(&event.model).await;
}

async fn recheck_translated(translation: &PageTranslation) {
    match Page::on_site().find(translation.page_id).await {
        Ok(Some(page)) => recheck(&page).await,
        Ok(None) => {}
        Err(error) => laravel::report(error),
    }
}

async fn recheck(page: &Page) {
    // The listeners stay registered while the module is switched off.
    if !crate::checker::enabled() {
        return;
    }
    if let Err(error) = crate::checker::check_page(page).await {
        laravel::report(error);
    }
}
