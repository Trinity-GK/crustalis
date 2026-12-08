use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tags", |table| {
            table.id();
            table.string("name").length(40);
            // The address below `/tags/`, from the name: lower case, words joined by dashes.
            table.string("slug").length(80).unique();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("page_tag", |table| {
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.foreign_id("tag_id").constrained().cascade_on_delete();
            table.unique(["page_id", "tag_id"]);
        })
        .await
}
