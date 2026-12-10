use laravel::db::AnyTransaction;

/// Each person's own chat or webhook address for notifications (docs/notifications.md).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notification_hooks", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // Encrypted: an incoming-webhook address is all it takes to post to that chat.
            table.text("url");
            // Shown to the owner: like `example.slack.com` without the secret part.
            table.string("host").length(255);
            table.string("last_status").length(100).nullable();
            table.timestamp("last_delivered_at").nullable();
            table.timestamps();
            table.unique(["user_id"]);
        })
        .await
}
