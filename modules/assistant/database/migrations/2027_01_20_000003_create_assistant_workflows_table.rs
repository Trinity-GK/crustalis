use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Instructions staff save once and start from the assistant on any admin page.
    tx.schema()
        .create("assistant_workflows", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            table.string("name");
            table.text("instructions");
            table.timestamps();
            table.index(["site_id"]);
        })
        .await
}
