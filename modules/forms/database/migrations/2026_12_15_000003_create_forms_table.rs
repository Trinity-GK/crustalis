use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("forms", |table| {
            table.id();
            table.string("name");
            table.string("slug");
            table.text("fields");
            table.text("success_message");
            table.string("notify").nullable();
            table.timestamps();
        })
        .await
}
