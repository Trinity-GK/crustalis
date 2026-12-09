use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Every link the published pages contain, and how it answered when last checked
    // (`support::link_checker`). Long URLs are found by their SHA-256, not an index on the URL.
    tx.schema()
        .create("links", |table| {
            table.id();
            table.string("url_hash").length(64).unique();
            table.text("url");
            table.boolean("external");
            // `unchecked`, `ok`, `redirected`, `broken` or `skipped`.
            table.string("status").length(20).default("unchecked").index();
            table.integer("status_code").nullable();
            table.string("note").length(255).nullable();
            table.timestamp("checked_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("link_pages", |table| {
            table.id();
            table.foreign_id("link_id").constrained().cascade_on_delete();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.unique(["link_id", "page_id"]);
        })
        .await
}
