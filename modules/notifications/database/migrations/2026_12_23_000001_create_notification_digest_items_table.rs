use laravel::db::Transaction;

/// Emails waiting for someone's daily digest (docs/notifications.md).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notification_digest_items", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.text("message");
            table.text("params");
            table.string("url").length(2048).nullable();
            table.timestamps();
            table.index(["user_id"]);
        })
        .await
}
