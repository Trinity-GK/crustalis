use laravel::db::AnyTransaction;

/// Forms belong to a site (docs/multi-site.md); existing ones to the default site.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("forms", |table| {
            table.big_integer("site_id").default(1);
            table.index(["site_id", "slug"]);
        })
        .await
}
