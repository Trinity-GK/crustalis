use laravel::db::AnyTransaction;

/// Shared editing sessions (docs/features/co-editing.md): one per page and language, the Yjs
/// updates people send to it until they're merged into its state, and who changed it since the
/// last save. All go with their page.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("co_editing_sessions", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            // Empty for the page's original language.
            table.string("locale").length(20);
            // The page's `updated_at` the document started from, or was last saved as.
            table.timestamp("base");
            // The merged document, as one Yjs update.
            table.binary("state");
            table.boolean("seeded");
            // Who is starting the document from the saved page, and since when.
            table.big_integer("seeding_by").nullable();
            table.timestamp("seeding_at").nullable();
            table.timestamps();
            table.unique(["page_id", "locale"]);
        })
        .await?;

    tx.schema()
        .create("co_editing_updates", |table| {
            table.id();
            table.foreign_id("session_id").references("co_editing_sessions").cascade_on_delete();
            table.big_integer("user_id").nullable().index();
            table.binary("data");
            table.timestamp("created_at");
        })
        .await?;

    tx.schema()
        .create("co_editing_authors", |table| {
            table.id();
            table.foreign_id("session_id").references("co_editing_sessions").cascade_on_delete();
            table.big_integer("user_id").index();
            // Their role can't publish pages: their changes wait for a save that goes live.
            table.boolean("writer");
            // They changed the document since the last save.
            table.boolean("unsaved");
            table.timestamps();
            table.unique(["session_id", "user_id"]);
        })
        .await?;

    Ok(())
}
