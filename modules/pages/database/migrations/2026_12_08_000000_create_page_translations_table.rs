use laravel::db::AnyTransaction;

/// Until 2.0 the kernel's `add_languages` made this table, so a site that ran that one already has
/// it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("page_translations").await? {
        return Ok(());
    }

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
