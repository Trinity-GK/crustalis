use laravel::db::AnyTransaction;

/// Media and folders per site (docs/multi-site.md). `site_id` null means shared with every site,
/// which is what all existing files and folders become. Until 2.0 the kernel's `media_per_site`
/// added these columns, so a site that ran that one already has them.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_column("media", "site_id").await? {
        return Ok(());
    }

    for table in ["media", "media_folders"] {
        tx.schema()
            .alter(table, |table| {
                table.big_integer("site_id").nullable();
                table.index(["site_id"]);
            })
            .await?;
    }

    Ok(())
}
