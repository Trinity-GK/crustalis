use laravel::db::AnyTransaction;

/// Webhooks belong to a site and hear only its pages (docs/multi-site.md); existing ones to the
/// default site.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("webhooks", |table| {
            table.big_integer("site_id").default(1);
            table.index(["site_id"]);
        })
        .await
}
