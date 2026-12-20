//! One queue for everything members flag (docs/features/reports.md). Modules say what members may
//! report through the kernel's `Module::reportable` hook and never depend on this module: it takes
//! the reports (`site`), shows them to staff under Admin → Reports and resolves them with the
//! subject's own actions (`admin`), and tells each reporter the outcome. Off with
//! `REPORTS_ENABLED=false`: the report button goes and nothing else changes.

pub mod admin;
pub mod models;
pub mod site;
pub mod suspensions;
mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{
    forbid_while_impersonating, require_password, require_permission, require_staff_two_factor, require_verified_email,
};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{AccountHooks, Extensions, Module, SectionFuture, SeedHooks, Task, reportable};
use cms_kernel::notices::{Channel, Kind};
use cms_kernel::support::i18n::{Bundle, trans};

use crate::models::{REASONS, Report};

pub static MODULE: Reports = Reports;

pub struct Reports;

/// Staff need this for Admin → Reports; grant it in Admin → Roles (admins hold it already).
pub const MANAGE: Permission = Permission::Module("reports.manage");

pub const NEW_REPORT: &str = "reports.new";
pub const RESOLVED_NOTICE: &str = "reports.resolved";

const NOTICES: &[Kind] = &[
    Kind::new(NEW_REPORT, "Something new was reported").defaults(&[Channel::InApp]),
    Kind::new(RESOLVED_NOTICE, "The outcome of something I reported"),
];

#[derive(Debug, Clone, Section)]
pub struct ReportsConfig {
    /// Whether members may report, and staff see Admin → Reports.
    #[env("REPORTS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Reports {
    fn name(&self) -> &'static str {
        "reports"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn SeedHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ReportsConfig>().enabled
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route
                .post("/reports", site::store)
                // Staff viewing the site as a member don't report things in their name.
                .middleware((Authenticate, forbid_while_impersonating, require_verified_email));
        }
        if role.serves_admin() {
            route
                .prefix("/admin/reports")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.put("/{subject}", admin::update);
                    route
                        .post("/{subject}/suspension", suspensions::store)
                        .middleware(require_password);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Resolve what members report")]
    }

    fn notices(&self) -> &'static [Kind] {
        NOTICES
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    /// The site's report button shows while this runs, with the reasons to choose from; the admin's
    /// sidebar shows Admin → Reports.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        let enabled = laravel::config().section::<ReportsConfig>().enabled;
        match bundle {
            Bundle::Site => Some(json!({
                "enabled": enabled,
                "reasons": REASONS.iter().map(|(key, label)| json!({ "key": key, "label": trans(label) })).collect::<Vec<_>>(),
            })),
            Bundle::Admin => Some(json!({ "enabled": enabled })),
        }
    }
}

impl AccountHooks for Reports {
    /// Their reports, without what staff did about them.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let reports = Report::query().filter(Report::reporter_id.eq(user.id)).get().await?;
            if reports.is_empty() {
                return Ok(None);
            }
            Ok(Some(json!(
                reports
                    .iter()
                    .map(|report| json!({
                        "module": report.module,
                        "kind": report.kind,
                        "subject_id": report.subject_id,
                        "reason": report.reason,
                        "note": report.note,
                        "status": report.status,
                        "created_at": report.created_at,
                    }))
                    .collect::<Vec<_>>()
            )))
        })
    }

    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            Report::query().filter(Report::reporter_id.eq(user.id)).delete().await?;
            Ok(())
        })
    }
}

impl SeedHooks for Reports {
    /// A few open reports on the first things members can see (the comments module's approved
    /// comments, in a showcase with comments), by the showcase's members.
    fn showcase(&self) -> Task<'_> {
        Box::pin(async move {
            let members: Vec<User> = User::query()
                .filter(User::role.eq("user"))
                .order_by(User::id)
                .limit(10)
                .get()
                .await?
                .into_iter()
                .filter(|member| !member.is_suspended())
                .take(3)
                .collect();
            let Some(first) = members.first() else {
                return Ok(());
            };
            let mut found = Vec::new();
            for (module, kind) in reportable::kinds() {
                let Some(reportable) = reportable::find(module, kind.key) else {
                    continue;
                };
                for id in 1..=50 {
                    if found.len() == 2 {
                        break;
                    }
                    let subject = reportable.subject(kind.key, id, Some(first)).await?;
                    if subject.is_some_and(|subject| {
                        subject
                            .author_id
                            .is_none_or(|author| members.iter().all(|member| member.id != author))
                    }) {
                        found.push((module, kind.key, id));
                    }
                }
            }
            let reports: [(usize, usize, &str, &str); 4] = [
                (0, 0, "spam", "Same link as in the other posts."),
                (0, 1, "spam", ""),
                (0, 2, "abuse", ""),
                (1, 0, "other", "Looks like it was meant for someone else."),
            ];
            for (subject, member, reason, note) in reports {
                let (Some((module, kind, id)), Some(reporter)) = (found.get(subject), members.get(member)) else {
                    continue;
                };
                laravel::model::create!(Report {
                    module: *module,
                    kind: *kind,
                    subject_id: *id,
                    reporter_id: reporter.id,
                    reason,
                    note,
                })
                .await?;
            }
            Ok(())
        })
    }
}
