use laravel::db::AnyTransaction;

/// Tags belong to a site (docs/multi-site.md); existing ones to the default site. Until 2.0 the
/// kernel's `tags_and_audit_per_site` did this, so a site that ran that one already has it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_column("tags", "site_id").await? {
        return Ok(());
    }

    tx.schema()
        .alter("tags", |table| {
            table.big_integer("site_id").default(1);
            table.drop_unique(["slug"]);
            table.unique(["site_id", "slug"]);
        })
        .await
}
