use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

/// An installed plugin package, for every site: its manifest and files as checked at upload.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct Plugin {
    pub id: u64,
    pub key: String,
    pub name: String,
    pub version: String,
    /// `plugin.json`, as checked.
    #[ts(skip)]
    pub manifest: String,
    /// The block templates and translations, a JSON object by path.
    #[ts(skip)]
    pub files: String,
    /// SHA-256 of the signed file list.
    pub digest: String,
    /// The trusted key that signed it, or `None` for an unsigned package.
    pub signed_by: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// A plugin on one site: whether it's switched on there, and its settings there.
#[model]
pub struct PluginSite {
    pub id: u64,
    pub plugin_id: u64,
    pub site_id: u64,
    pub enabled: bool,
    /// The saved settings, a JSON object of stored values by key.
    pub settings: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A plugin's WebAssembly component, as uploaded.
#[model]
pub struct PluginCode {
    pub id: u64,
    pub plugin_id: u64,
    /// The package digest it came with.
    pub digest: String,
    pub code: Vec<u8>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One value a plugin keeps on a site.
#[model]
pub struct PluginRecord {
    pub id: u64,
    pub plugin_id: u64,
    pub site_id: u64,
    /// The person the record is about, or 0.
    pub user_id: u64,
    pub collection: String,
    pub key: String,
    pub value: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
