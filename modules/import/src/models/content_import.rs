use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

/// One WordPress or Markdown import: summarised first (`pending`), then run from the queue. It
/// belongs to the site it was uploaded on.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct ContentImport {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub user_id: Option<u64>,
    pub kind: String,
    pub file_name: String,
    #[serde(skip)]
    pub path: String,
    pub fallback_author_id: Option<u64>,
    pub status: String,
    pub total: i32,
    #[default]
    pub processed: i32,
    /// JSON: the dry run's counts, then the run's.
    pub summary: Option<String>,
    pub error: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(ContentImport);

impl ContentImport {
    pub fn is_running(&self) -> bool {
        matches!(self.status.as_str(), "queued" | "running")
    }
}

/// What an imported item became (`kind` is `page` or `media`), so a second run updates it.
#[model]
pub struct ContentImportLink {
    pub id: u64,
    pub kind: String,
    pub source: String,
    pub external_id: String,
    pub target_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// An old address of imported content, such as `/?p=12`, answered with a permanent redirect.
#[model]
pub struct ContentImportRedirect {
    pub id: u64,
    pub path: String,
    pub page_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
