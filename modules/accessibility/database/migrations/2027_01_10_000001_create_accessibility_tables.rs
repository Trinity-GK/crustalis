use laravel::db::AnyTransaction;

/// What the accessibility check found on each live page, and when each site was last checked
/// (docs/features/accessibility.md).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // A page's problems are replaced each time it's checked. `message` and `hint` are English with
    // `:name` placeholders, filled from `params` (JSON) in the reader's language.
    tx.schema()
        .create("accessibility_problems", |table| {
            table.id();
            table.big_integer("site_id");
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.string("locale").length(20);
            table.string("rule").length(40);
            table.string("severity").length(10);
            table.string("message").length(255);
            table.string("hint").length(500);
            table.text("params");
            table.timestamps();
            table.index(["site_id", "page_id"]);
        })
        .await?;

    tx.schema()
        .create("accessibility_runs", |table| {
            table.id();
            table.big_integer("site_id").unique();
            table.integer("pages").default(0);
            table.integer("problems").default(0);
            table.timestamps();
        })
        .await?;

    Ok(())
}
