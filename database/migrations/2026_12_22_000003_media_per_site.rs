use laravel::db::AnyTransaction;

/// `sites.shared_media` chooses which new uploads on a site get: shared with every site (the
/// default, as before), or the site's own (docs/multi-site.md). Until 2.0 this also added `site_id`
/// to the media tables, which the media module's `media_and_folders_per_site` does now.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("sites", |table| {
            table.boolean("shared_media").default(true);
        })
        .await
}
