use laravel::model::model;
use laravel::time::Timestamp;
use serde::Serialize;
use ts_rs::TS;

/// One of the sites this installation serves (docs/multi-site.md). Requests pick theirs by host
/// name; the default site answers on every host no other site lists.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct Site {
    pub id: u64,
    pub key: String,
    pub name: String,
    /// A JSON list of host names, like `["shop.example.com"]`.
    #[ts(skip)]
    pub hosts: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// The site everything belonged to before there were several, and the fallback for unknown hosts.
pub const DEFAULT_SITE: u64 = 1;

impl Site {
    pub fn host_names(&self) -> Vec<String> {
        serde_json::from_str(&self.hosts).unwrap_or_default()
    }

    pub fn answers_on(&self, host: &str) -> bool {
        self.host_names().iter().any(|name| name.eq_ignore_ascii_case(host))
    }
}

/// A short summary for the admin's site switcher.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SiteChoice {
    pub id: u64,
    pub name: String,
}
