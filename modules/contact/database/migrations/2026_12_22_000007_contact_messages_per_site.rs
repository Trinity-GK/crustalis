use laravel::db::AnyTransaction;

/// Messages belong to the site they were sent on (docs/multi-site.md); existing ones to the default site.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("contact_messages", |table| {
            table.big_integer("site_id").default(1);
            table.index(["site_id"]);
        })
        .await
}
