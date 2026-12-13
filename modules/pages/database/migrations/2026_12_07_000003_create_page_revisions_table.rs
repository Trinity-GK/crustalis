use laravel::db::AnyTransaction;

/// Until 2.0 the kernel's `create_content_and_token_tables` made this table, so a site that ran
/// that one already has it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("page_revisions").await? {
        return Ok(());
    }

    tx.schema()
        .create("page_revisions", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.string("title");
            table.string("slug");
            table.string("excerpt").length(500).nullable();
            table.long_text("body");
            table.string("status").length(20);
            table.timestamp("created_at").index();
        })
        .await
}
