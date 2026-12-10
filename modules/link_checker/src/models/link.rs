use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

/// A link found in published pages, with how it answered when last checked. See
/// `checker`.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct Link {
    pub id: u64,
    #[default]
    pub site_id: u64,
    #[serde(skip)]
    #[ts(skip)]
    pub url_hash: String,
    pub url: String,
    pub external: bool,
    /// `unchecked`, `ok`, `redirected`, `broken` or `skipped`.
    pub status: String,
    #[ts(type = "number | null")]
    pub status_code: Option<i64>,
    /// Why it's broken or skipped, or where it redirects.
    pub note: Option<String>,
    #[ts(type = "string | null")]
    pub checked_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Link);

impl Link {
    pub fn broken() -> laravel::db::Builder<Self> {
        Self::on_site().filter(Self::status.eq("broken"))
    }
}
