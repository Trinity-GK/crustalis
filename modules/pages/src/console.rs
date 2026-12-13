//! The pages module's scheduled work: purging the trash and announcing scheduled pages that went
//! live, on every site.

use laravel::cache;
use laravel::config::Config;
use laravel::console::{Console, command};
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use laravel::time::Timestamp;

use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::models::Page;
use cms_kernel::support::{content_cache, sites};

/// Purges pages trashed over 30 days ago (`TRASH_DAYS`) on every site.
#[command("pages:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let pages = purge_every_site().await?;

    console.info(format!("Purged {pages} trashed page(s)."));

    Ok(())
}

/// Scheduled pages go live by themselves once their time comes; this refreshes what's cached for
/// visitors (the home page list, menus, the sitemap) when one did since the last run.
#[command("pages:publish-scheduled")]
pub async fn publish_scheduled(console: &mut Console) -> laravel::Result<()> {
    const CHECKED: &str = "pages:scheduled-checked-at";

    let now = laravel::now().timestamp();
    let since: Option<Timestamp> = cache::get(CHECKED).await?;

    let refreshed = publish_on_every_site(since).await?;
    if refreshed > 0 {
        console.info(format!(
            "Scheduled pages went live; the caches of {refreshed} site(s) were refreshed."
        ));
    }

    cache::put(CHECKED, now, 7.days()).await?;

    Ok(())
}

async fn purge_every_site() -> laravel::Result<u64> {
    let mut pages = 0;
    for site in sites::ids().await? {
        sites::enter(site);
        pages += Page::purge_trash().await?;
    }
    sites::leave();

    Ok(pages)
}

/// Announces the pages that went live on each site since `since`, and refreshes the caches of the
/// sites that have any. Returns how many sites' caches were refreshed.
async fn publish_on_every_site(since: Option<Timestamp>) -> laravel::Result<usize> {
    let mut refreshed = 0;
    for site in sites::ids().await? {
        sites::enter(site);
        let went_live = match since {
            Some(since) => Page::went_live_since(since).await?,
            None => Vec::new(),
        };

        for page in &went_live {
            cms_kernel::emit!(cms_kernel::events::PageWentLive { page: page.clone() });
        }

        if since.is_none() || !went_live.is_empty() {
            content_cache::changed().await?;
            cms_kernel::emit!(cms_kernel::events::ContentChanged {});
            refreshed += 1;
        }
    }
    sites::leave();

    Ok(refreshed)
}

/// The trash is purged with the kernel's pruning (`SCHEDULE_PRUNE`), scheduled pages announced at
/// `SCHEDULE_PUBLISH`.
#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let times = config.section::<ScheduleConfig>();
    for (command, expression) in [
        ("pages:prune", &times.prune),
        ("pages:publish-scheduled", &times.publish),
    ] {
        if let Some(expression) = ScheduleConfig::when(expression) {
            schedule
                .command(command)
                .cron(expression)
                .on_one_runner()
                .without_overlapping();
        }
    }
}
