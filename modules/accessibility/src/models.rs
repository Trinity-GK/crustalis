//! What the check found on each page, and each site's last check.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "accessibility_problems", hooks)]
pub struct Finding {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub page_id: u64,
    pub locale: String,
    pub rule: String,
    /// `error` or `warning`.
    pub severity: String,
    pub message: String,
    pub hint: String,
    /// `{ "name": "value" }` for the message's and hint's placeholders.
    pub params: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Finding);

/// A site's latest full check.
#[model(table = "accessibility_runs", hooks)]
pub struct Run {
    pub id: u64,
    #[default]
    pub site_id: u64,
    #[default]
    pub pages: i64,
    #[default]
    pub problems: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Run);
