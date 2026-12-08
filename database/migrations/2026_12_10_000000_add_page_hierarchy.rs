use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("pages", |table| {
            // A page may sit under another; its address is then `/pages/{parent path}/{slug}`.
            table.foreign_id("parent_id").nullable().references("pages").null_on_delete();
            // The full address below `/pages/`, kept in step with the parents' slugs.
            table.string("path").length(1000).default("");
        })
        .await?;

    tx.schema()
        .alter("page_translations", |table| {
            table.string("path").length(1000).default("");
        })
        .await?;

    tx.schema()
        .alter("menu_items", |table| {
            // A link may open a submenu of the links under it (one level deep).
            table.foreign_id("parent_id").nullable().references("menu_items").cascade_on_delete();
        })
        .await?;

    tx.query("UPDATE pages SET path = slug").statement().await?;
    tx.query("UPDATE page_translations SET path = slug").statement().await?;

    Ok(())
}
