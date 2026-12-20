//! The accessibility check (docs/features/accessibility.md): `accessibility:check` (scheduled at
//! `SCHEDULE_ACCESSIBILITY`, or *Check now* under Admin → Accessibility) checks every live page as
//! the site renders it, and saving a page checks it again; the screen also shows the theme's colour
//! contrast. Staff who can see pages use it. Off with `ACCESSIBILITY_ENABLED=false`, removed with
//! `npm run module:remove accessibility`.

pub mod admin;
pub mod checker;
pub mod contrast;
pub mod listeners;
pub mod models;
pub mod rules;

use laravel::auth::Authenticate;
use laravel::config::Config;
use laravel::console::{Console, command};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{Card, DashboardHooks, Extensions, Module, SeedHooks, Task};
use cms_kernel::support::i18n::Bundle;

use crate::checker::AccessibilityConfig;
use crate::models::Finding;

pub static MODULE: Accessibility = Accessibility;

pub struct Accessibility;

impl Module for Accessibility {
    fn name(&self) -> &'static str {
        "accessibility"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn DashboardHooks>(self);
        extensions.add::<dyn SeedHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<AccessibilityConfig>().enabled
    }

    /// Scan results, for the admin.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["accessibility_problems", "accessibility_runs"]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if !role.serves_admin() {
            return;
        }
        // The same guards as the core's admin pages; the problems belong to pages.
        route
            .prefix("/admin/accessibility")
            .middleware((
                Authenticate,
                require_permission(Permission::AdminAccess),
                require_permission(cms_module_pages::permissions::PAGES_VIEW),
                require_verified_email,
                require_staff_two_factor,
            ))
            .group(|route| {
                route.get("/", admin::accessibility::index);
                route
                    .post("/checks", admin::accessibility_checks::store)
                    .middleware(Throttle::per_minute(2).bucket("accessibility-checks"));
            });
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": checker::enabled() })),
            Bundle::Site => None,
        }
    }
}

impl DashboardHooks for Accessibility {
    /// Pages with problems, on the overview.
    fn dashboard(&self, user: &User) -> Option<Card> {
        let user = user.clone();
        Some(Box::pin(async move {
            if !user.can_do(cms_module_pages::permissions::PAGES_VIEW).await? {
                return Ok(None);
            }
            let pages: Vec<u64> = Finding::on_site()
                .filter(Finding::severity.eq(rules::ERROR))
                .distinct()
                .pluck(Finding::page_id)
                .await?;
            let pages = pages.len();
            Ok((pages > 0).then(|| json!({ "pages": pages })))
        }))
    }
}

impl SeedHooks for Accessibility {
    /// A finished check of the demo's pages, so Admin → Accessibility shows its list and the date.
    fn demo(&self) -> Task<'_> {
        Box::pin(async {
            match checker::enabled() {
                true => checker::check_all().await.map(|_| ()),
                false => Ok(()),
            }
        })
    }
}

/// Checks every live page on every site.
#[command("accessibility:check")]
pub async fn check(console: &mut Console) -> laravel::Result<()> {
    let outcome = checker::check_every_site().await?;
    console.info(format!(
        "Checked {} page(s) on every site; {} problem(s).",
        outcome.pages, outcome.problems
    ));
    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let accessibility = config.section::<AccessibilityConfig>();
    if !accessibility.enabled {
        return;
    }
    if let Some(expression) = ScheduleConfig::when(&accessibility.schedule) {
        schedule
            .command("accessibility:check")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
