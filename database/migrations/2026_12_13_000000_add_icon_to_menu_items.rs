use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("menu_items", |table| {
            // An icon from the menus module's content_icons.json, such as `lucide:house`.
            table.string("icon").length(60).nullable();
        })
        .await
}
