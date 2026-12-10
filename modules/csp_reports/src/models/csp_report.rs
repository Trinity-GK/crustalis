use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use ts_rs::TS;

/// A kind of Content-Security-Policy violation browsers reported (`POST /csp-reports`), counted
/// rather than stored one row per report. Nothing about the visitor is kept: no address, no query
/// string, and only the origin of what was blocked.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct CspReport {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub directive: String,
    pub blocked: String,
    pub document_path: String,
    pub count: i64,
    /// First seen.
    #[ts(type = "string")]
    pub created_at: Timestamp,
    /// Last seen.
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(CspReport);

/// Reports older than this (by last sighting) are pruned by `csp-reports:prune`.
pub const RETENTION_DAYS: i64 = 30;

/// Distinct violations kept at most. Anyone can post reports, so new kinds past this are dropped
/// (known ones still count) rather than letting the table grow without bound.
pub const MAX_KINDS: u64 = 1000;

/// One violation, already reduced to what's stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Violation {
    pub directive: String,
    pub blocked: String,
    pub document_path: String,
}

impl CspReport {
    /// Counts one more sighting of `violation`.
    pub async fn record(violation: &Violation) -> laravel::Result<()> {
        let existing = Self::on_site()
            .filter(
                Self::directive.eq(&violation.directive)
                    & Self::blocked.eq(&violation.blocked)
                    & Self::document_path.eq(&violation.document_path),
            )
            .first()
            .await?;

        match existing {
            Some(mut report) => {
                let count = report.count + 1;
                update!(report { count: count }).await?;
            }
            None if Self::on_site().count().await? >= MAX_KINDS => {}
            None => {
                create!(CspReport {
                    directive: &violation.directive,
                    blocked: &violation.blocked,
                    document_path: &violation.document_path,
                    count: 1i64,
                })
                .await?;
            }
        }

        Ok(())
    }

    /// Deletes reports not seen for [`RETENTION_DAYS`].
    pub async fn prune() -> laravel::Result<u64> {
        let cutoff = laravel::now().minus(RETENTION_DAYS.days()).timestamp();

        Self::query().filter(Self::updated_at.lt(cutoff)).delete().await
    }
}
