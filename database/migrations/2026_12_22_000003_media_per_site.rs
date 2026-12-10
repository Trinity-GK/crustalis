use laravel::db::AnyTransaction;

/// Media and folders per site (docs/multi-site.md). `site_id` null means shared with every site,
/// which is what all existing files and folders become. `sites.shared_media` chooses which new
/// uploads on a site get: shared (the default, as before), or the site's own.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for table in ["media", "media_folders"] {
        tx.schema()
            .alter(table, |table| {
                table.big_integer("site_id").nullable();
                table.index(["site_id"]);
            })
            .await?;
    }

    tx.schema()
        .alter("sites", |table| {
            table.boolean("shared_media").default(true);
        })
        .await?;

    Ok(())
}
