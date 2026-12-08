//! Content-Security-Policy violations browsers reported, most recent first, for roles with
//! `csp_reports.view`. A steady stream for one source usually means the policy needs an origin
//! (a new embed or CDN); a burst on one page can mean injected markup.

use laravel::inertia::{self, Page, props};

use crate::models::{CSP_REPORT_RETENTION_DAYS, CspReport};

pub async fn index() -> laravel::Result<Page> {
    let reports = CspReport::query()
        .order_by(CspReport::updated_at.desc())
        .paginate(50)
        .await?
        .with_query_string();

    Ok(inertia::render(
        "admin/CspReports",
        props! { reports, "retentionDays" => CSP_REPORT_RETENTION_DAYS },
    ))
}
