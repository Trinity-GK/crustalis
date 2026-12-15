use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("pages", |table| {
            table.id();
            table.foreign_id("author_id").nullable().references("users").null_on_delete();
            table.string("title");
            table.string("slug").unique();
            table.string("excerpt").length(500).nullable();
            table.long_text("body");
            table.string("status").length(20).default("draft").index();
            table.timestamp("published_at").nullable();
            table.timestamps();
        })
        .await
}
