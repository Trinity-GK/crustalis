use laravel::db::AnyTransaction;

/// The first answer to each `Idempotency-Key` a token sent, kept a day so a retry gets the same
/// answer instead of doing the work twice (`api:prune`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("api_idempotency_keys", |table| {
            table.id();
            table
                .foreign_id("token_id")
                .references("personal_access_tokens")
                .cascade_on_delete();
            table.string("key").length(255);
            table.string("fingerprint").length(64);
            table.integer("status");
            table.text("response").nullable();
            table.timestamps();
            table.unique(["token_id", "key"]);
            table.index(["created_at"]);
        })
        .await
}
