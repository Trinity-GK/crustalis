use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("page_changes", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            // Empty for the page's original language, otherwise the translation's language.
            table.string("locale").length(8).default("");
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.string("title");
            table.string("slug");
            table.string("excerpt").length(500).nullable();
            table.long_text("body");
            table.timestamps();
            table.unique(["page_id", "locale"]);
        })
        .await
}
