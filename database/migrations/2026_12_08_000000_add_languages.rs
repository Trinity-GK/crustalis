use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("locale").length(8).nullable();
        })
        .await?;

    tx.schema()
        .create("page_translations", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.string("locale").length(8);
            table.string("title");
            table.string("slug");
            table.string("excerpt").length(500).nullable();
            table.long_text("body");
            table.timestamps();
            table.unique(["page_id", "locale"]);
            table.unique(["locale", "slug"]);
        })
        .await
}
