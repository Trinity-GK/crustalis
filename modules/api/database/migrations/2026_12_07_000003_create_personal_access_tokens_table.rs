use laravel::db::AnyTransaction;

/// Personal access tokens. Until 2.1 the kernel's `create_content_and_token_tables` made this
/// table, so a site that ran that one already has it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("personal_access_tokens").await? {
        return Ok(());
    }

    tx.schema()
        .create("personal_access_tokens", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name").length(100);
            table.string("token_hash").length(64).unique();
            table.string("prefix").length(12);
            table.text("abilities");
            table.timestamp("last_used_at").nullable();
            table.timestamp("expires_at").nullable();
            table.timestamps();
        })
        .await
}
