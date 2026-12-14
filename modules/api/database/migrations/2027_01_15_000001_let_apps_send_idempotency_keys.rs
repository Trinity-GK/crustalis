use laravel::db::AnyTransaction;

/// An app's connection keeps its own `Idempotency-Key`s, as a personal token does: each row has
/// one or the other, and goes when it does.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("api_idempotency_keys", |table| {
            table.foreign_id("token_id").nullable().change();
            table
                .foreign_id("oauth_connection_id")
                .nullable()
                .references("oauth_connections")
                .cascade_on_delete();
            table.unique(["oauth_connection_id", "key"]);
        })
        .await
}
