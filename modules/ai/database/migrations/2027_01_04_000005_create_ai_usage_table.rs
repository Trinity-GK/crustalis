use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One row per site and month (`2027-01`): what the monthly budget is checked against.
    tx.schema()
        .create("ai_usage", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("month").length(7);
            table.big_integer("requests").default(0);
            table.big_integer("tokens").default(0);
            table.unique(["site_id", "month"]);
        })
        .await
}
