use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("page_redirects", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            // Empty for the page's original language, otherwise the translation's language.
            table.string("locale").length(8).default("");
            // A slug the page (or its translation) used to have.
            table.string("slug");
            table.timestamps();
            table.unique(["locale", "slug"]);
        })
        .await
}
