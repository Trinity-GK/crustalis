//! A report: one member's flag on one subject, open until staff resolve it.

use laravel::model::model;
use laravel::time::Timestamp;

/// Waiting for staff.
pub const OPEN: &str = "open";
/// Staff decided, with an action or without one.
pub const RESOLVED: &str = "resolved";

/// Why someone reports, in the order the form offers them.
pub const REASONS: &[(&str, &str)] = &[
    ("spam", "Spam or advertising"),
    ("abuse", "Harassment or hate"),
    ("private", "Someone's private information"),
    ("illegal", "Something illegal"),
    ("other", "Something else"),
];

/// What staff chose when nothing needed doing.
pub const NO_ACTION: &str = "none";
/// Suspending the subject's author, offered by the reports module itself.
pub const SUSPEND: &str = "suspend";

#[model(table = "reports", hooks)]
pub struct Report {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub module: String,
    pub kind: String,
    pub subject_id: u64,
    pub reporter_id: u64,
    pub reason: String,
    #[default]
    pub note: String,
    /// `open` or `resolved`.
    #[default]
    pub status: String,
    #[default]
    pub resolution: Option<String>,
    #[default]
    pub resolved_by: Option<u64>,
    #[default]
    pub resolved_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Report);

impl Report {
    /// Open reports of one subject on the current site.
    pub fn open_on(module: &str, kind: &str, subject_id: u64) -> laravel::db::Builder<Self> {
        Self::on_site()
            .filter(Self::module.eq(module.to_owned()))
            .filter(Self::kind.eq(kind.to_owned()))
            .filter(Self::subject_id.eq(subject_id))
            .filter(Self::status.eq(OPEN))
    }

    /// The key that names its subject in addresses: `<module>.<kind>.<id>`.
    pub fn subject_key(&self) -> String {
        format!("{}.{}.{}", self.module, self.kind, self.subject_id)
    }
}
