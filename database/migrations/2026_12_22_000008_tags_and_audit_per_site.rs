use laravel::db::AnyTransaction;

/// Tags and the audit log belong to a site (docs/multi-site.md); existing rows to the default site.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("tags", |table| {
            table.big_integer("site_id").default(1);
            table.drop_unique(["slug"]);
            table.unique(["site_id", "slug"]);
        })
        .await?;

    tx.schema()
        .alter("audit_logs", |table| {
            table.big_integer("site_id").default(1);
            table.index(["site_id", "id"]);
        })
        .await
}
