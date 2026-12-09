use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("webhooks", |table| {
            table.id();
            table.string("name").length(100);
            table.string("url").length(2048);
            // Encrypted with APP_KEY: the key deliveries are signed with.
            table.text("secret");
            table.boolean("active").default(true);
            table.string("last_status").length(255).nullable();
            table.timestamp("last_delivered_at").nullable();
            table.timestamps();
        })
        .await
}
