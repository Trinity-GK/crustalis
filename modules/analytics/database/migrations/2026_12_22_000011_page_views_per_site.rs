use laravel::db::AnyTransaction;

/// Views are counted per site (docs/multi-site.md); existing ones belong to the default site.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("page_views", |table| {
            table.big_integer("site_id").default(1);
        })
        .await?;

    tx.schema()
        .alter("page_view_totals", |table| {
            table.big_integer("site_id").default(1);
            table.drop_unique(["day", "path"]);
            table.unique(["site_id", "day", "path"]);
        })
        .await?;

    tx.schema()
        .alter("page_view_referrers", |table| {
            table.big_integer("site_id").default(1);
            table.drop_unique(["day", "host"]);
            table.unique(["site_id", "day", "host"]);
        })
        .await
}
