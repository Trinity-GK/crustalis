use laravel::db::AnyTransaction;

/// Audiences saved by name to reuse in campaigns: a language and the same filter campaigns keep.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("newsletter_audiences", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            table.string("name").length(80);
            table.string("locale").length(16).nullable();
            table.text("filter").default("{}");
            table.timestamps();
            table.unique(["site_id", "name"]);
        })
        .await
}
