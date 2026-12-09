use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contact_messages", |table| {
            table.id();
            table.string("name").length(120);
            table.string("email");
            table.text("message");
            // The page's language when it was sent, for replying in it.
            table.string("locale").length(8);
            table.timestamp("read_at").nullable();
            table.timestamps();
            table.index(["read_at"]);
        })
        .await
}
