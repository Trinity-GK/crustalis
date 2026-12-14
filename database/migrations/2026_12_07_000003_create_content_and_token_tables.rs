use laravel::db::AnyTransaction;

/// Settings and API tokens. Until 2.0 this also made the media table, which the media module
/// makes now (`create_media_table`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("settings", |table| {
            table.string("key").length(64).primary();
            table.text("value");
            table.timestamp("updated_at").nullable();
        })
        .await?;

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
