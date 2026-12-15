use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notification_choices", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind").length(80);
            table.string("channel").length(20);
            table.boolean("enabled");
            table.timestamps();
            table.unique(["user_id", "kind", "channel"]);
        })
        .await
}
