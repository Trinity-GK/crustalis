use laravel::db::AnyTransaction;

/// Until 2.0 the kernel's `add_page_hierarchy` added this column, so a site that ran that one
/// already has it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_column("menu_items", "parent_id").await? {
        return Ok(());
    }

    tx.schema()
        .alter("menu_items", |table| {
            // A link may open a submenu of the links under it (one level deep).
            table.foreign_id("parent_id").nullable().references("menu_items").cascade_on_delete();
        })
        .await
}
