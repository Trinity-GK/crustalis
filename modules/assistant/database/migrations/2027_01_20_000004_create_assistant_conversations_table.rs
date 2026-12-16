use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One person's conversation with the assistant: its turns, and the changes waiting for their
    // approval. Deleted after ASSISTANT_RETENTION_DAYS without a new message.
    tx.schema()
        .create("assistant_conversations", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            table.big_integer("user_id");
            table.string("title");
            table.json("turns");
            table.json("pending");
            table.timestamps();
            table.index(["site_id", "user_id"]);
            table.index(["updated_at"]);
        })
        .await
}
