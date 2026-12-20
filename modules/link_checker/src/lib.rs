//! The broken-link checker: `links:check` (scheduled at `SCHEDULE_LINKS`, or *Check now* under
//! Admin → Broken links) checks every link in published pages (see `checker`), and the overview
//! warns while some are broken. Staff who can see pages use it.
//! Off with `LINK_CHECKER_ENABLED=false`, removed with `npm run module:remove link_checker`.

pub mod admin;
pub mod checker;
pub mod models;
pub mod tools;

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
use cms_kernel::modules::{Card, DashboardHooks, Extensions, Module};
use cms_kernel::support::i18n::Bundle;

use crate::checker::LinkCheckConfig;
use crate::models::Link;

pub static MODULE: LinkChecker = LinkChecker;

pub struct LinkChecker;

impl Module for LinkChecker {
    fn name(&self) -> &'static str {
        "link_checker"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn DashboardHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<LinkCheckConfig>().enabled
    }

    /// Scan results, for the admin.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["link_pages", "links"]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            // The same guards as the core's admin pages; the links belong to pages.
            route
                .prefix("/admin/links")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(cms_module_pages::permissions::PAGES_VIEW),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::links::index);
                    route
                        .post("/checks", admin::link_checks::store)
                        .middleware(Throttle::per_minute(2).bucket("link-checks"));
                });
        }
    }

    fn notices(&self) -> &'static [cms_kernel::notices::Kind] {
        NOTICES
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<LinkCheckConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

impl DashboardHooks for LinkChecker {
    fn dashboard(&self, user: &User) -> Option<Card> {
        let user = user.clone();
        Some(Box::pin(async move {
            if !user.can_do(cms_module_pages::permissions::PAGES_VIEW).await? {
                return Ok(None);
            }
            let broken = Link::broken().count().await?;
            Ok((broken > 0).then(|| json!({ "broken": broken })))
        }))
    }
}

/// More links are broken than before the last check, for staff who edit pages.
pub const BROKEN_LINKS: &str = "link_checker.broken";

const NOTICES: &[cms_kernel::notices::Kind] = &[cms_kernel::notices::Kind::new(
    BROKEN_LINKS,
    "The link checker found new broken links",
)];

pub async fn notify_broken(broken: u64) {
    use cms_kernel::notices::{self, Audience, Notice};

    notices::send(
        Notice::new(
            BROKEN_LINKS,
            Audience::Permission(cms_module_pages::permissions::PAGES_EDIT),
            "The link checker found broken links: :count in all",
        )
        .with("count", broken.to_string())
        .link("/admin/links"),
    )
    .await;
}

/// Checks every link in published pages, site by site (see `checker`).
#[command("links:check")]
pub async fn check(console: &mut Console) -> laravel::Result<()> {
    let (links, broken) = checker::check_every_site().await?;

    console.info(format!("Checked {links} link(s) on every site; {broken} broken."));

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let links = config.section::<LinkCheckConfig>();
    if !links.enabled {
        return;
    }
    if let Some(expression) = ScheduleConfig::when(&links.schedule) {
        schedule
            .command("links:check")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
