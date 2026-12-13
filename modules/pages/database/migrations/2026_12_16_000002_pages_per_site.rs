use laravel::db::AnyTransaction;

/// Pages belong to a site (docs/multi-site.md); existing ones to the default site. Until 2.0 the
/// kernel's `create_sites_table` added this column, so a site that ran that one already has it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_column("pages", "site_id").await? {
        return Ok(());
    }

    tx.schema()
        .alter("pages", |table| {
            table.big_integer("site_id").default(1);
            table.index(["site_id"]);
        })
        .await
}
