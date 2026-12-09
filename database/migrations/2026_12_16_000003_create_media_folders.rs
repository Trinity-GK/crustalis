use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("media_folders", |table| {
            table.id();
            // Deleting a folder that still holds anything is refused in the handler, so this
            // cascade only matters for rows removed by hand.
            table.foreign_id("parent_id").nullable().references("media_folders").cascade_on_delete();
            table.string("name").length(100);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("media", |table| {
            table.foreign_id("folder_id").nullable().references("media_folders").null_on_delete();
            table.text("caption").nullable();
        })
        .await
}
