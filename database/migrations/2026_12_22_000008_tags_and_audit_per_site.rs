use laravel::db::AnyTransaction;

/// The audit log belongs to a site (docs/multi-site.md); existing rows to the default site. Until
/// 2.0 this also did tags, which the pages module's `tags_per_site` does now.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("audit_logs", |table| {
            table.big_integer("site_id").default(1);
            table.index(["site_id", "id"]);
        })
        .await
}
