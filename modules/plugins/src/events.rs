//! Events for the plugins that listed them in `code.events`: page events, and what modules
//! announce (`Announced`). Each is queued, so a slow or failing plugin never holds up the change,
//! and runs on the event's site. The people an announced event names reach each plugin as a person
//! token of its own.

use laravel::event::{Event, listener};
use laravel::model::{Created, Deleted, Updated};
use laravel::queue::{Queueable, job};
use serde_json::json;

use cms_kernel::events::Announced;
use cms_kernel::support::sites;
use cms_module_pages::events::PageWentLive;
use cms_module_pages::models::{Page, PageStatus};

use crate::registry;

#[listener]
pub async fn plugins_page_created(event: Event<Created<Page>>) {
    heard("page.created", &event.model).await;
    if event.model.is_live() {
        heard("page.went_live", &event.model).await;
    }
}

/// Publishing by hand goes live here; a scheduled page goes live with `PageWentLive` when its time
/// comes.
#[listener]
pub async fn plugins_page_updated(event: Event<Updated<Page>>) {
    heard("page.updated", &event.model).await;
    if event.changes.has(Page::status) && event.model.is_live() {
        heard("page.went_live", &event.model).await;
    }
}

#[listener]
pub async fn plugins_page_deleted(event: Event<Deleted<Page>>) {
    heard("page.deleted", &event.model).await;
}

#[listener]
pub async fn plugins_page_went_live(event: Event<PageWentLive>) {
    heard("page.went_live", &event.page).await;
}

#[listener]
pub async fn plugins_announced(event: Event<Announced>) {
    for active in hearing(event.site_id, event.name) {
        let mut data = event.data.clone();
        for (field, person) in &event.people {
            match crate::people::token_for(active.plugin.id, event.site_id, person).await {
                Ok(token) => data[*field] = json!(token),
                Err(error) => return laravel::report(error),
            }
        }
        queue(&active, event.site_id, event.name, data.to_string()).await;
    }
}

/// The plugins on `site` that hear `event`.
fn hearing(site: u64, event: &str) -> Vec<registry::Active> {
    // The listeners stay registered while the module is switched off.
    if !laravel::config().section::<crate::PluginsConfig>().enabled {
        return Vec::new();
    }
    registry::on(site)
        .into_iter()
        .filter(|active| {
            active
                .plugin
                .manifest
                .code
                .as_ref()
                .is_some_and(|code| code.events.iter().any(|name| name == event))
        })
        .collect()
}

/// Queues `event` for one plugin. Failures are reported, never passed on to the change that
/// caused it.
async fn queue(active: &registry::Active, site: u64, event: &str, data: String) {
    let job = PluginEvent {
        plugin: active.plugin.manifest.id.clone(),
        site,
        event: event.to_owned(),
        data,
    };
    if let Err(error) = job.dispatch().await {
        laravel::report(error);
    }
}

/// Queues `event` for each plugin on the page's site that hears it.
async fn heard(event: &str, page: &Page) {
    let plugins = hearing(page.site_id, event);
    if plugins.is_empty() {
        return;
    }
    let data = json!({
        "id": page.id,
        "kind": page.content_type,
        "slug": page.slug,
        "title": page.title,
        "status": match page.status {
            PageStatus::Draft => "draft",
            PageStatus::Published => "published",
        },
        "live": page.is_live(),
    })
    .to_string();
    for active in &plugins {
        queue(active, page.site_id, event, data.clone()).await;
    }
}

/// One event for one plugin. Not retried: the plugin's failure is logged by the runtime.
#[derive(Queueable)]
pub struct PluginEvent {
    pub plugin: String,
    pub site: u64,
    pub event: String,
    pub data: String,
}

#[job(tries = 1, timeout = 1.minutes())]
impl PluginEvent {
    async fn handle(self) -> laravel::Result<()> {
        // Switched off or removed since it was queued: nothing to do.
        let Some(active) = registry::on(self.site)
            .into_iter()
            .find(|active| active.plugin.manifest.id == self.plugin)
        else {
            return Ok(());
        };
        let Some(code) = &active.plugin.code else {
            return Ok(());
        };
        sites::enter(self.site);
        code.on_event(&active.caller, &self.event, &self.data).await;
        sites::leave();
        Ok(())
    }
}
