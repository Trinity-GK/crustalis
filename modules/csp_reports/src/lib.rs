//! Content-Security-Policy violation reports. While the module is on, the kernel's policy asks
//! browsers to report violations to `/csp-reports` (see `Module::csp_reports`), where they're
//! counted without anything about the visitor; staff with `csp_reports.view` read them under
//! Admin → CSP reports, and `csp-reports:prune` drops those not seen for 30 days.
//! Off with `CSP_REPORTS_ENABLED=false`, removed with `npm run module:remove csp_reports`.

pub mod admin;
pub mod models;
pub mod reports;
pub mod tools;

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
use cms_kernel::modules::Module;
use cms_kernel::support::i18n::Bundle;

use crate::models::CspReport;

pub static MODULE: CspReports = CspReports;

pub struct CspReports;

/// Staff need this to read the reports; grant it in Admin → Roles (admins hold it already). The key
/// is the one the kernel used before the module existed, so roles keep their grants.
pub const VIEW: Permission = Permission::Module("csp_reports.view");

/// Where browsers post violations, on both services.
const ENDPOINT: &str = "/csp-reports";

#[derive(Debug, Clone, Section)]
pub struct CspReportsConfig {
    /// Whether browsers are asked to report violations, and the reports are listed.
    #[env("CSP_REPORTS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for CspReports {
    fn name(&self) -> &'static str {
        "csp_reports"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<CspReportsConfig>().enabled
    }

    /// Browsers report violations as visitors browse.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["csp_reports"]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        // Browsers post without a session or CSRF token.
        route
            .post(ENDPOINT, reports::store)
            .middleware((
                Throttle::per_minute(30).bucket("csp-reports"),
                LimitBody::bytes(32 * 1024),
            ))
            .without_middleware::<PreventRequestForgery>();

        if role.serves_admin() {
            route.get("/admin/csp-reports", admin::index).middleware((
                Authenticate,
                require_permission(Permission::AdminAccess),
                require_permission(VIEW),
                require_verified_email,
                require_staff_two_factor,
            ));
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(VIEW, "View Content-Security-Policy violation reports")]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn csp_reports(&self) -> Option<&'static str> {
        Some(ENDPOINT)
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<CspReportsConfig>().enabled })),
            Bundle::Site => None,
        }
    }
}

/// Deletes reports not seen for 30 days (scheduled with the kernel's `cms:prune`, at `SCHEDULE_PRUNE`).
#[command("csp-reports:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let reports = CspReport::prune().await?;

    console.info(format!("Deleted {reports} old CSP report(s)."));

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let times = config.section::<ScheduleConfig>();
    if let Some(expression) = ScheduleConfig::when(&times.prune) {
        schedule
            .command("csp-reports:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
