use laravel::db::AnyTransaction;

/// Shareable preview links: a draft anyone with the link may see until it expires or is revoked.
/// Only a hash of each link's token is stored, so the table never holds a usable link.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("page_previews", |table| {
            table.id();
            table.big_integer("page_id").index();
            table.big_integer("created_by").nullable();
            table.string("token_hash").length(64).unique();
            table.timestamp("expires_at");
            table.timestamps();
        })
        .await
}
