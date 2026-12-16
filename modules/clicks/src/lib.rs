//! Each page a visitor opens and each click, kept without cookies or personal data, so the site
//! needs no consent banner for it: staff with `clicks.view` see each visitor's path through the
//! site that day under Admin → Clicks. The site's script (`resources/js/site/FooterItem.vue`)
//! reports them to `site::store`, which says what's kept and why it's anonymous. A visitor can't be
//! followed from one day to the next, and events are deleted after `CLICKS_RETENTION_DAYS`.
//! Off with `CLICKS_ENABLED=false`, paused by staff under Admin → Settings → Clicks, removed with
//! `npm run module:remove clicks`.

pub mod admin;
pub mod models;
pub mod site;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::console::{Console, command};
use laravel::http::middleware::{LimitBody, PreventRequestForgery, Throttle};
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::Permission;
use cms_kernel::modules::{Module, SectionFuture, Setting};
use cms_kernel::support::i18n::Bundle;

use crate::models::ClickEvent;

pub static MODULE: Clicks = Clicks;

pub struct Clicks;

/// Staff need this to see visitors' paths; grant it in Admin → Roles (admins hold it already).
pub const VIEW: Permission = Permission::Module("clicks.view");

/// Staff pause recording under Admin → Settings → Clicks.
const SETTINGS: &[Setting] = &[Setting::toggle("record", "Record pages and clicks").default("1")];

#[derive(Debug, Clone, Section)]
pub struct ClicksConfig {
    /// Whether pages and clicks are recorded and Admin → Clicks is served.
    #[env("CLICKS_ENABLED", default = true)]
    pub enabled: bool,
    /// Days events are kept before `clicks:prune` deletes them.
    #[env("CLICKS_RETENTION_DAYS", default = 30)]
    pub retention_days: i64,
}

pub fn config() -> ClicksConfig {
    laravel::config().section::<ClicksConfig>().clone()
}

/// Whether pages and clicks are recorded right now: the module is on and staff haven't paused it.
pub async fn recording() -> laravel::Result<bool> {
    Ok(config().enabled
        && cms_kernel::modules::settings::of("clicks".to_owned())
            .await?
            .toggle("record"))
}

impl Module for Clicks {
    fn name(&self) -> &'static str {
        "clicks"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ClicksConfig>().enabled
    }

    /// Events are recorded as visitors browse; no public page shows them.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["click_events"]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            // `sendBeacon` posts without a CSRF token.
            route
                .post("/clicks", site::store)
                .middleware((
                    Throttle::per_minute(120).bucket("clicks"),
                    LimitBody::bytes(site::MOST_BYTES),
                ))
                .without_middleware::<PreventRequestForgery>();
        }
        if role.serves_admin() {
            route
                .prefix("/admin/clicks")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(VIEW),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.get("/{visitor}", admin::show);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(VIEW, "View visitors' pages and clicks")]
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": config().enabled })),
            Bundle::Site => None,
        }
    }

    /// Tells the site's script to report pages and clicks, while they're recorded.
    fn shared_props<'a>(&'a self, bundle: Bundle, _locale: &'a str) -> SectionFuture<'a> {
        Box::pin(async move {
            if bundle != Bundle::Site || !recording().await? {
                return Ok(None);
            }

            Ok(Some(json!({ "record": true })))
        })
    }
}

/// Deletes events older than `CLICKS_RETENTION_DAYS` (scheduled with the kernel's `cms:prune`
/// times, at `SCHEDULE_PRUNE`).
#[command("clicks:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let deleted = ClickEvent::prune(config().retention_days).await?;

    console.info(format!("Deleted {deleted} old click event(s)."));

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let times = config.section::<ScheduleConfig>();
    if config.section::<ClicksConfig>().enabled
        && let Some(expression) = ScheduleConfig::when(&times.prune)
    {
        schedule
            .command("clicks:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
