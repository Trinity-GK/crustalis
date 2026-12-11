//! The assistant's view of Admin → CSP reports.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::VIEW;
use crate::models::{CspReport, RETENTION_DAYS};
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};

pub const TOOLS: &[Tool] = &[Tool {
    name: "csp_reports_list",
    title: "List Content-Security-Policy violations",
    description: "Lists the Content-Security-Policy violations browsers reported on this site, most recently seen first: the directive, what was blocked, the page and how often. A steady stream for one source usually means the policy needs that origin (a new embed or CDN); a burst on one page can mean injected markup. Reports not seen for 30 days are dropped.",
    input: r#"{"type":"object","properties":{"directive":{"type":"string","description":"Only this directive, such as script-src."},"limit":{"type":"integer","minimum":1,"maximum":100}}}"#,
    effect: Effect::Read,
    permission: Some(VIEW),
    run: list,
}];

#[derive(Deserialize)]
struct Filters {
    directive: Option<String>,
    limit: Option<u64>,
}

fn list(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: Filters = args(input)?;
        let mut query = CspReport::on_site();
        if let Some(directive) = filters.directive.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
            query = query.filter(CspReport::directive.eq(directive));
        }
        let reports: Vec<Value> = query
            .order_by(CspReport::updated_at.desc())
            .limit(limit(filters.limit))
            .get()
            .await?
            .into_iter()
            .map(|report| {
                json!({
                    "directive": report.directive,
                    "blocked": report.blocked,
                    "page": report.document_path,
                    "count": report.count,
                    "first_seen": report.created_at,
                    "last_seen": report.updated_at,
                })
            })
            .collect();
        Ok(json!({ "reports": reports, "kept_for_days": RETENTION_DAYS }))
    })
}
