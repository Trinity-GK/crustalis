use laravel::db::AnyTransaction;

/// Pictures members upload for their entries: library files, counted against each member's limits
/// (SUBMIT-4) and deleted with their account (SUBMIT-8).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submission_pictures", |table| {
            table.id();
            table.big_integer("site_id");
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.foreign_id("media_id").references("media").cascade_on_delete();
            table.timestamps();
            table.unique(["media_id"]);
            table.index(["user_id", "created_at"]);
        })
        .await
}
