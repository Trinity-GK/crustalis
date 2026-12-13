use laravel::model::model;

use crate::models::Page;

/// A content type defined in the admin: its definition, which `support::content_model` turns into
/// the `ContentType` the rest of the CMS reads. Its items are `pages` rows with its key.
#[model(hooks)]
pub struct ContentModel {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub key: String,
    pub singular: String,
    pub plural: String,
    pub prefix: String,
    pub icon: String,
    /// `Vec<FieldDef>` as JSON.
    pub fields: String,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
}

cms_kernel::site_owned!(ContentModel);

impl ContentModel {
    /// How many items of the type `key` the current site has, trashed ones included.
    pub async fn item_count(key: &str) -> laravel::Result<u64> {
        Page::on_site().filter(Page::content_type.eq(key)).count().await
    }
}
