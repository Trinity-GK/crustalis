use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notifications", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind").length(80);
            // English with :placeholders, translated for the reader when shown.
            table.string("message").length(500);
            table.text("params");
            table.string("url").length(500).nullable();
            table.timestamp("read_at").nullable();
            table.timestamps();
            table.index(["user_id", "read_at"]);
        })
        .await
}
