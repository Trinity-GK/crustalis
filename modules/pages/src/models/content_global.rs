use laravel::model::model;

/// A global defined in the admin: a single set of field values per site, such as the company's
/// address or the footer text. `support::globals` checks and stores it.
#[model(hooks)]
pub struct ContentGlobal {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub key: String,
    pub name: String,
    /// `Vec<FieldDef>` as JSON.
    pub fields: String,
    /// `{field: value}` as JSON.
    pub values: Option<String>,
    /// `{locale: {field: value}}` as JSON, the translatable fields only.
    pub translations: Option<String>,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
}

cms_kernel::site_owned!(ContentGlobal);
