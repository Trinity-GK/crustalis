use laravel::db::AnyTransaction;

/// Records a plugin keeps about one person carry their id (0 for the rest), so their data export
/// includes them and deleting their account deletes them.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("plugin_records", |table| {
            table.big_integer("user_id").default(0);
            table.drop_unique(["plugin_id", "site_id", "collection", "key"]);
            table.unique(["plugin_id", "site_id", "user_id", "collection", "key"]);
            table.index(["user_id"]);
        })
        .await
}
