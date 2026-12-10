use laravel::db::AnyTransaction;

/// Links are checked per site (docs/multi-site.md): `/about` is a different page on each. Existing
/// ones belong to the default site.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("links", |table| {
            table.big_integer("site_id").default(1);
            table.drop_unique(["url_hash"]);
            table.unique(["site_id", "url_hash"]);
        })
        .await
}
