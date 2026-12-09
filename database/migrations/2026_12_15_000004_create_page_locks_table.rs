use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("page_locks", |table| {
            table.id();
            table.foreign_id("page_id").references("pages").cascade_on_delete();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            // updated_at is the editor's last heartbeat; a lock older than the TTL has lapsed.
            table.timestamps();
            table.unique(["page_id"]);
        })
        .await
}
