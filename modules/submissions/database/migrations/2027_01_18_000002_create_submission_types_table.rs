use laravel::db::AnyTransaction;

/// The content types staff open to members on each site, and their limits (SUBMIT-1, SUBMIT-4).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submission_types", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("content_type").length(64);
            table.boolean("open").default(false);
            table.boolean("review").default(true);
            table.integer("per_day").default(5);
            table.integer("open_limit").default(10);
            table.timestamps();
            table.unique(["site_id", "content_type"]);
        })
        .await
}
