use laravel::db::AnyTransaction;

/// Redirects and the 404 log belong to a site (docs/multi-site.md); existing rows to the default site.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("redirects", |table| {
            table.big_integer("site_id").default(1);
            table.drop_unique(["from_path"]);
            table.unique(["site_id", "from_path"]);
        })
        .await?;

    tx.schema()
        .alter("not_found_paths", |table| {
            table.big_integer("site_id").default(1);
            table.drop_unique(["path"]);
            table.unique(["site_id", "path"]);
        })
        .await
}
