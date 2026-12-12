use laravel::db::AnyTransaction;

/// Imports belong to the site they were uploaded on (docs/multi-site.md); earlier ones to the
/// default site.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("content_imports", |table| {
            table.big_integer("site_id").default(1);
            table.index(["site_id"]);
        })
        .await
}
