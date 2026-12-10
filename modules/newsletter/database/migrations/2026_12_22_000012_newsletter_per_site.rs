use laravel::db::AnyTransaction;

/// Each site has its own subscribers and campaigns (docs/multi-site.md): the same address may
/// subscribe on two sites. Existing rows belong to the default site.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("newsletter_subscribers", |table| {
            table.big_integer("site_id").default(1);
            table.drop_unique(["email"]);
            table.unique(["site_id", "email"]);
        })
        .await?;

    tx.schema()
        .alter("newsletter_campaigns", |table| {
            table.big_integer("site_id").default(1);
            table.index(["site_id"]);
        })
        .await
}
