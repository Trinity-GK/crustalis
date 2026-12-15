use laravel::db::AnyTransaction;

/// What members reported, one row per person per subject (docs/features/reports.md).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("reports", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("module").length(64);
            table.string("kind").length(64);
            table.big_integer("subject_id");
            table.foreign_id("reporter_id").references("users").cascade_on_delete();
            table.string("reason").length(16);
            table.text("note").default("");
            table.string("status").length(12).default("open");
            table.string("resolution").length(64).nullable();
            table.big_integer("resolved_by").nullable();
            table.timestamp("resolved_at").nullable();
            table.timestamps();
            table.unique(["site_id", "module", "kind", "subject_id", "reporter_id"]);
            table.index(["site_id", "status"]);
        })
        .await
}
