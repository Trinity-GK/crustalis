use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A visitor's pages and clicks, kept for CLICKS_RETENTION_DAYS. The visitor is a hash under a
    // daily salt only the cache holds, never an address, a browser string or an account.
    tx.schema()
        .create("click_events", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            table.string("day").length(10);
            table.string("visitor").length(16);
            table.string("kind").length(10);
            table.string("path").length(255);
            table.string("element").length(100).nullable();
            table.string("label").length(100).nullable();
            table.string("target").length(255).nullable();
            table.timestamp("created_at");
            table.index(["site_id", "day", "visitor"]);
            table.index(["created_at"]);
        })
        .await
}
