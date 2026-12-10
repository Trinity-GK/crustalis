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
    /// Whether new uploads here go to the library every site shares, rather than this site's own.
    #[default]
    pub shared_media: bool,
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

/// Someone's role on one site where it differs from their role everywhere else (`users.role`),
/// so an editor of one site can be a plain user on another (docs/multi-site.md).
#[model]
#[derive(TS)]
#[ts(export)]
pub struct SiteRole {
    pub id: u64,
    pub site_id: u64,
    pub user_id: u64,
    pub role: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}
