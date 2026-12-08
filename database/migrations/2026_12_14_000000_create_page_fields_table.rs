use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("page_fields", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            // The module that declares the field, and its key there (`Module::page_fields`).
            table.string("module").length(60);
            table.string("key").length(60);
            table.text("value");
            table.unique(["page_id", "module", "key"]);
        })
        .await
}
