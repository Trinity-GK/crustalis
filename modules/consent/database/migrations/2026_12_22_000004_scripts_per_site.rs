use laravel::db::Transaction;

/// Third-party scripts belong to a site (docs/multi-site.md); existing ones to the default site.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("third_party_scripts", |table| {
            table.big_integer("site_id").default(1);
            table.index(["site_id"]);
        })
        .await
}
