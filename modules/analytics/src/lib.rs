//! Page-view analytics without cookies or personal data (see `page_views`), with visitors'
//! countries (`countries`), campaigns, goals (`goals`) and Core Web Vitals (`vitals`). Views are
//! counted by web middleware the kernel runs for every installed module, goals and vitals are
//! reported by the site's script, all are rolled up by `analytics:aggregate`, and staff with
//! `analytics.view` see them on the admin overview.
//! Off with `ANALYTICS_ENABLED=false`, paused by staff under Admin → Settings → Analytics, removed
//! with `npm run module:remove analytics`.

pub mod admin;
pub mod countries;
pub mod goals;
pub mod page_views;
pub mod site;
pub mod tools;
pub mod vitals;

use laravel::auth::Authenticate;
use laravel::config::Config;
use laravel::console::{Console, command};
use laravel::http::MiddlewareGroup;
use laravel::http::middleware::{LimitBody, PreventRequestForgery, Throttle};
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{Card, Check, DashboardHooks, Extensions, Module, SectionFuture, Setting};
use cms_kernel::support::i18n::Bundle;
use cms_kernel::support::sites::Scoped;

use crate::countries::Refresh;
use crate::page_views::AnalyticsConfig;

pub static MODULE: Analytics = Analytics;

pub struct Analytics;

/// Staff need this to see the overview's "Site visits" card. The key is the one the kernel used
/// before the module existed, so roles keep their grants.
pub const VIEW: Permission = Permission::Module("analytics.view");
/// Staff need this to add and remove goals.
pub const GOALS: Permission = Permission::Module("analytics.goals");

const SETTINGS: &[Setting] = &[Setting::toggle("count", "Count page views").default("1")];

fn config() -> AnalyticsConfig {
    laravel::config().section::<AnalyticsConfig>().clone()
}

/// Whether views are counted right now: the module is on and staff haven't paused it.
pub async fn counting() -> laravel::Result<bool> {
    Ok(config().enabled
        && cms_kernel::modules::settings::of("analytics".to_owned())
            .await?
            .toggle("count"))
}

/// Whether visitors' browsers report Web Vitals.
pub fn vitals_on() -> bool {
    config().vitals
}

impl Module for Analytics {
    fn name(&self) -> &'static str {
        "analytics"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn DashboardHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<AnalyticsConfig>().enabled
    }

    /// Page views, campaigns, goals and web vitals are counted as visitors browse; no page shows them.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &[
            "analytics_goal_hits",
            "analytics_goal_totals",
            "page_view_campaigns",
            "page_view_countries",
            "page_view_days",
            "page_view_referrers",
            "page_view_totals",
            "page_views",
            "web_vital_totals",
            "web_vitals",
        ]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(VIEW, "View site analytics"), (GOALS, "Manage analytics goals")]
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn site_scoped(&self) -> &'static [Scoped] {
        &[Scoped::Site("goal", "analytics_goals")]
    }

    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new().with(page_views::count_page_views)
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            // `sendBeacon` posts without a CSRF token.
            route
                .prefix("/analytics")
                .middleware((Throttle::per_minute(60).bucket("analytics"), LimitBody::bytes(8 * 1024)))
                .group(|route| {
                    route
                        .post("/goals", site::goals::store)
                        .without_middleware::<PreventRequestForgery>();
                    route
                        .post("/vitals", site::vitals::store)
                        .without_middleware::<PreventRequestForgery>();
                });
        }
        if role.serves_admin() {
            route
                .prefix("/admin/analytics")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(GOALS),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/goals", admin::goals::index);
                    route.post("/goals", admin::goals::store);
                    route.delete("/goals/{goal}", admin::goals::destroy);
                });
        }
    }

    fn checks(&self, config: &Config) -> Vec<Check> {
        let analytics = config.section::<AnalyticsConfig>();
        if !analytics.countries || std::path::Path::new(&analytics.geoip_database).exists() {
            return Vec::new();
        }

        vec![Check::warning(
            "Visitors’ countries aren’t counted until the country database is fetched: run `laravel analytics:geoip`, or wait for its daily task",
        )]
    }

    /// For the site's script while views are counted: the goals it reports and whether it
    /// measures Web Vitals.
    fn shared_props<'a>(&'a self, bundle: Bundle, _locale: &'a str) -> SectionFuture<'a> {
        Box::pin(async move {
            if bundle != Bundle::Site || !counting().await? {
                return Ok(None);
            }

            Ok(Some(
                json!({ "goals": goals::reported().await?, "vitals": vitals_on() }),
            ))
        })
    }
}

impl DashboardHooks for Analytics {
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

/// Rolls page views, goals and Web Vitals up into daily totals and deletes raw rows from before
/// yesterday.
#[command("analytics:aggregate")]
pub async fn aggregate(console: &mut Console) -> laravel::Result<()> {
    let pruned = page_views::aggregate().await?;

    if pruned > 0 {
        console.info(format!("Page views rolled up; {pruned} old raw view(s) deleted."));
    }

    Ok(())
}

/// Fetches the country database when it's missing or a month old; `--force` fetches it anyway.
#[command("analytics:geoip")]
pub async fn geoip(
    /// Fetch it even when the copy is current.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    match countries::refresh(force).await? {
        Refresh::Off => console.info("Countries are off (ANALYTICS_COUNTRIES=false)."),
        Refresh::Fresh => console.info("The country database is current."),
        Refresh::Downloaded(source) => console.info(format!(
            "Fetched the country database from {}.",
            match source {
                countries::Source::DbIp => "DB-IP",
                countries::Source::MaxMind => "MaxMind",
            }
        )),
    }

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
    if analytics.countries
        && let Some(expression) = ScheduleConfig::when(&analytics.geoip_schedule)
    {
        schedule
            .command("analytics:geoip")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
