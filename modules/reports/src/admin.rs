//! Admin → Reports (`reports.manage`): what members reported on this site, one row per subject with
//! how many reported it and why, and resolving a subject with an action its module offers, with no
//! action, or by suspending its author.

use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use cms_kernel::models::{Permission, User};
use cms_kernel::modules::reportable::{self, HIDE};
use cms_kernel::notices::{self, Audience, Notice};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;
use cms_kernel::support::i18n::trans;
use cms_kernel::support::seo;

use crate::RESOLVED_NOTICE;
use crate::models::{NO_ACTION, OPEN, REASONS, RESOLVED, Report, SUSPEND};

/// The most subjects the queue shows at once, most reported first.
const SHOWN: usize = 200;
/// How much of a subject's text the queue shows.
const EXCERPT: usize = 400;

#[laravel::query]
pub struct ReportFilters {
    #[default]
    status: String,
}

/// A reported subject in the queue.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ReportedSubject")]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// `<module>.<kind>.<id>`, as the resolve address names it.
    pub key: String,
    pub module: String,
    pub kind: String,
    pub subject_id: u64,
    /// The kind's title, translated.
    pub kind_title: String,
    /// `None` once the subject is gone, or its module isn't running.
    pub title: Option<String>,
    pub excerpt: String,
    pub url: Option<String>,
    pub author: Option<String>,
    /// How many people reported it, and for each reason.
    pub count: usize,
    pub reasons: BTreeMap<String, usize>,
    /// What reporters wrote, newest first, without who wrote it.
    pub notes: Vec<String>,
    #[ts(type = "string")]
    pub first_reported_at: laravel::time::Timestamp,
    /// What staff may do: the module's actions, then suspending the author when allowed.
    pub actions: Vec<ActionRow>,
    /// For resolved subjects: what was done.
    pub resolution: Option<String>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ReportActionChoice")]
pub struct ActionRow {
    pub key: String,
    pub title: String,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<ReportFilters>,
) -> laravel::Result<Page> {
    let status = if filters.status == RESOLVED { RESOLVED } else { OPEN };
    let reports = Report::on_site()
        .filter(Report::status.eq(status))
        .order_by(Report::id.desc())
        .limit(5_000)
        .get()
        .await?;
    let subjects = rows(reports, &user).await?;
    let open = Report::on_site().filter(Report::status.eq(OPEN)).count().await?;

    Ok(inertia::render(
        "admin/reports/Index",
        props! {
            subjects,
            "filter" => status,
            "open" => open,
            "reasons" => REASONS.iter().map(|(key, label)| json!({ "key": key, "label": trans(label) })).collect::<Vec<_>>(),
        },
    ))
}

/// `reports` gathered by subject: open ones most reported first, resolved ones latest first.
pub async fn rows(reports: Vec<Report>, staff: &User) -> laravel::Result<Vec<Row>> {
    let mut by_subject: Vec<(String, Vec<Report>)> = Vec::new();
    for report in reports {
        let key = report.subject_key();
        match by_subject.iter_mut().find(|(subject, _)| *subject == key) {
            Some((_, list)) => list.push(report),
            None => by_subject.push((key, vec![report])),
        }
    }
    if by_subject.first().is_some_and(|(_, reports)| reports[0].status == OPEN) {
        by_subject.sort_by_key(|(_, reports)| std::cmp::Reverse(reports.len()));
    }
    by_subject.truncate(SHOWN);

    let may_suspend = staff.can_do(Permission::UsersManage).await?;
    let mut rows = Vec::with_capacity(by_subject.len());
    for (key, reports) in by_subject {
        rows.push(row(key, reports, may_suspend).await?);
    }
    Ok(rows)
}

async fn row(key: String, reports: Vec<Report>, may_suspend: bool) -> laravel::Result<Row> {
    let first = &reports[0];
    let (module, kind, subject_id) = (first.module.clone(), first.kind.clone(), first.subject_id);
    let reportable = reportable::find(&module, &kind);
    let subject = match reportable {
        Some(reportable) => reportable.subject(&kind, subject_id, None).await?,
        None => None,
    };
    let kind_title = reportable::kinds()
        .into_iter()
        .find(|(name, offered)| *name == module && offered.key == kind)
        .map(|(_, offered)| trans(offered.title))
        .unwrap_or_else(|| kind.clone());

    let author = match subject.as_ref().and_then(|subject| subject.author_id) {
        Some(id) => User::find(id)
            .await?
            .map(|author| format!("{} <{}>", author.name, author.email)),
        None => None,
    };
    let mut actions: Vec<ActionRow> = match (reportable, &subject) {
        (Some(reportable), Some(_)) => reportable
            .actions(&kind)
            .iter()
            .map(|action| ActionRow {
                key: action.key.to_owned(),
                title: trans(action.title),
            })
            .collect(),
        _ => Vec::new(),
    };
    if may_suspend && subject.as_ref().is_some_and(|subject| subject.author_id.is_some()) {
        actions.push(ActionRow {
            key: SUSPEND.to_owned(),
            title: trans("Suspend the author"),
        });
    }

    let mut reasons = BTreeMap::new();
    for report in &reports {
        *reasons.entry(report.reason.clone()).or_insert(0) += 1;
    }
    let excerpt = subject
        .as_ref()
        .map(|subject| shorten(&subject.excerpt))
        .unwrap_or_default();

    Ok(Row {
        key,
        kind_title,
        title: subject.as_ref().map(|subject| subject.title.clone()),
        // Modules give a path on the site; staff may be on the admin's own address.
        url: subject
            .as_ref()
            .and_then(|subject| subject.url.as_deref())
            .map(|url| match url.starts_with('/') {
                true => format!("{}{url}", seo::site_base()),
                false => url.to_owned(),
            }),
        excerpt,
        author,
        count: reports.len(),
        reasons,
        notes: reports
            .iter()
            .filter(|report| !report.note.is_empty())
            .map(|report| report.note.clone())
            .collect(),
        first_reported_at: reports
            .iter()
            .map(|report| report.created_at)
            .min()
            .unwrap_or(first.created_at),
        resolution: first.resolution.as_deref().map(|action| match action {
            NO_ACTION => trans("Left as it was"),
            SUSPEND => trans("Suspended the author"),
            action => reportable
                .and_then(|reportable| reportable.actions(&kind).iter().find(|offered| offered.key == action))
                .map_or_else(|| action.to_owned(), |offered| trans(offered.title)),
        }),
        actions,
        module,
        kind,
        subject_id,
    })
}

fn shorten(text: &str) -> String {
    match text.chars().count() > EXCERPT {
        true => format!("{}…", text.chars().take(EXCERPT).collect::<String>().trim_end()),
        false => text.to_owned(),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Resolution {
    #[validate(required, max_length(64))]
    pub action: String,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(subject): Params<String>,
    Valid(input): Valid<Resolution>,
) -> laravel::Result<Redirect> {
    let (module, kind, id) = parse_key(&subject).ok_or_else(|| laravel::abort(404))?;
    if input.action == SUSPEND {
        invalid!(action => "Suspend the author with its own button, which asks for your password.");
    }
    let done = resolve(&user, &module, &kind, id, &input.action).await?;
    inertia::flash("toast", done)?;

    Ok(Redirect::back())
}

/// `<module>.<kind>.<id>`.
pub fn parse_key(key: &str) -> Option<(String, String, u64)> {
    let mut parts = key.splitn(3, '.');
    let (module, kind, id) = (parts.next()?, parts.next()?, parts.next()?.parse().ok()?);
    Some((module.to_owned(), kind.to_owned(), id))
}

/// Resolves the open reports of one subject with `action` (REPORT-5, REPORT-6), and returns the
/// toast that says so. Shared with the AI tools. Callers check the password for `SUSPEND` first.
pub async fn resolve(staff: &User, module: &str, kind: &str, id: u64, action: &str) -> laravel::Result<&'static str> {
    let reports = Report::open_on(module, kind, id).get().await?;
    if reports.is_empty() {
        return Err(laravel::abort(404));
    }
    let reportable = reportable::find(module, kind);
    let subject = match reportable {
        Some(reportable) => reportable.subject(kind, id, None).await?,
        None => None,
    };

    let (outcome, toast) = match action {
        NO_ACTION => (
            "Staff looked at what you reported and left it as it is.",
            "Reports closed without action.",
        ),
        SUSPEND => {
            let Some(author_id) = subject.as_ref().and_then(|subject| subject.author_id) else {
                invalid!(action => "This has no author to suspend.");
            };
            suspend(staff, author_id).await?;
            if let Some(reportable) =
                reportable.filter(|reportable| reportable.actions(kind).iter().any(|offered| offered.key == HIDE))
            {
                reportable.act(kind, id, HIDE, staff).await?;
            }
            (
                "Staff took down what you reported and suspended its author.",
                "Author suspended.",
            )
        }
        action => {
            let offered = reportable
                .filter(|_| subject.is_some())
                .filter(|reportable| reportable.actions(kind).iter().any(|offered| offered.key == action));
            let Some(reportable) = offered else {
                invalid!(action => "Choose one of the actions offered.");
            };
            reportable.act(kind, id, action, staff).await?;
            ("Staff took action on what you reported.", "Reports resolved.")
        }
    };

    let now = laravel::now().timestamp();
    for mut report in reports {
        update!(report {
            status: RESOLVED,
            resolution: Some(action.to_owned()),
            resolved_by: Some(staff.id),
            resolved_at: Some(now),
        })
        .await?;
        notices::send(Notice::new(
            RESOLVED_NOTICE,
            Audience::User(report.reporter_id),
            outcome,
        ))
        .await;
    }

    let title = subject
        .map(|subject| subject.title)
        .unwrap_or_else(|| format!("{module} {kind} {id}"));
    Entry::new("report.resolved", format!("Resolved the reports of {title}"))
        .by(staff.id)
        .with(json!({ "module": module, "kind": kind, "subject_id": id, "action": action }))
        .record()
        .await;

    Ok(toast)
}

/// Suspends a reported author: never staff, never the person resolving (REPORT-6).
async fn suspend(staff: &User, author_id: u64) -> laravel::Result<()> {
    if !staff.can_do(Permission::UsersManage).await? {
        return Err(laravel::abort(403));
    }
    let Some(mut author) = User::find(author_id).await? else {
        invalid!(action => "The author's account is gone.");
    };
    // Staff on any site, not only this one: an account is the same everywhere (as Admin → Users).
    if author.id == staff.id
        || author.permissions_anywhere().await?.contains(&Permission::AdminAccess)
        || !staff.outranks(&author).await?
    {
        invalid!(action => "Staff accounts can't be suspended from here.");
    }
    if !author.is_suspended() {
        update!(author {
            suspended_at: Some(laravel::now().timestamp())
        })
        .await?;
        Entry::new("user.suspended", format!("Suspended {}", author.email))
            .by(staff.id)
            .on("user", author.id)
            .record()
            .await;
        // What they wrote leaves the site's cached pages and sitemap with them.
        content_cache::changed().await?;
    }
    Ok(())
}
