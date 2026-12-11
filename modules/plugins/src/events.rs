//! Page events for the plugins that listed them in `code.events`: each is queued, so a slow or
//! failing plugin never holds up the change, and runs on the page's site.

use laravel::event::{Event, listener};
use laravel::model::{Created, Deleted, Updated};
use laravel::queue::{Queueable, job};
use serde_json::json;

use cms_kernel::events::PageWentLive;
use cms_kernel::models::{Page, PageStatus};
use cms_kernel::support::sites;

use crate::registry;

#[listener]
pub async fn plugins_page_created(event: Event<Created<Page>>) {
    heard("page.created", &event.model).await;
}

#[listener]
pub async fn plugins_page_updated(event: Event<Updated<Page>>) {
    heard("page.updated", &event.model).await;
}

#[listener]
pub async fn plugins_page_deleted(event: Event<Deleted<Page>>) {
    heard("page.deleted", &event.model).await;
}

#[listener]
pub async fn plugins_page_went_live(event: Event<PageWentLive>) {
    heard("page.went_live", &event.page).await;
}

/// Queues `event` for each plugin on the page's site that hears it. Failures are reported, never
/// passed on to the change that caused them.
async fn heard(event: &str, page: &Page) {
    // The listeners stay registered while the module is switched off.
    if !laravel::config().section::<crate::PluginsConfig>().enabled {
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
    for active in registry::on(page.site_id) {
        let hears = active
            .plugin
            .manifest
            .code
            .as_ref()
            .is_some_and(|code| code.events.iter().any(|name| name == event));
        if !hears {
            continue;
        }
        let job = PluginEvent {
            plugin: active.plugin.manifest.id.clone(),
            site: page.site_id,
            event: event.to_owned(),
            data: data.clone(),
        };
        if let Err(error) = job.dispatch().await {
            laravel::report(error);
        }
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
