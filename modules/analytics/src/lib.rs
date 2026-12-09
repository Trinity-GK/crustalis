//! Page-view analytics without cookies or personal data (see `page_views`). Views are counted by
//! web middleware the kernel runs for every installed module, rolled up by `analytics:aggregate`,
//! and shown to staff with `analytics.view` on the admin overview.
//! Off with `ANALYTICS_ENABLED=false`, paused by staff under Admin → Settings → Analytics, removed
//! with `npm run module:remove analytics`.

pub mod page_views;
pub mod tools;

use laravel::config::Config;
use laravel::console::{Console, command};
use laravel::http::MiddlewareGroup;
use laravel::schedule::{self, Schedule};

use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{Card, Module, Setting};

use crate::page_views::AnalyticsConfig;

pub static MODULE: Analytics = Analytics;

pub struct Analytics;

/// Staff need this to see the overview's "Site visits" card. The key is the one the kernel used
/// before the module existed, so roles keep their grants.
pub const VIEW: Permission = Permission::Module("analytics.view");

const SETTINGS: &[Setting] = &[Setting::toggle("count", "Count page views").default("1")];

/// Whether views are counted right now: the module is on and staff haven't paused it.
pub async fn counting() -> laravel::Result<bool> {
    Ok(laravel::config().section::<AnalyticsConfig>().enabled
        && cms_kernel::modules::settings::of("analytics".to_owned())
            .await?
            .toggle("count"))
}

impl Module for Analytics {
    fn name(&self) -> &'static str {
        "analytics"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<AnalyticsConfig>().enabled
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(VIEW, "View site analytics")]
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new().with(page_views::count_page_views)
    }

    fn dashboard(&self, user: &User) -> Option<Card> {
        let user = user.clone();
        Some(Box::pin(async move {
            if !user.can_do(VIEW).await? || !counting().await? {
                return Ok(None);
            }
            Ok(Some(serde_json::to_value(page_views::summary().await?)?))
        }))
    }
}

/// Rolls page views up into daily totals and deletes raw views from before yesterday.
#[command("analytics:aggregate")]
pub async fn aggregate(console: &mut Console) -> laravel::Result<()> {
    let pruned = page_views::aggregate().await?;

    console.info(format!("Page views rolled up; {pruned} old raw view(s) deleted."));

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let analytics = config.section::<AnalyticsConfig>();
    if !analytics.enabled {
        return;
    }
    if let Some(expression) = ScheduleConfig::when(&analytics.schedule) {
        schedule
            .command("analytics:aggregate")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
