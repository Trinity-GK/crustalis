use laravel::db::AnyTransaction;

/// Settings. Until 2.0 this also made the media table, which the media module makes now
/// (`create_media_table`), and until 2.1 the API tokens' table, which the api module makes now
/// (`create_personal_access_tokens_table`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("settings", |table| {
            table.string("key").length(64).primary();
            table.text("value");
            table.timestamp("updated_at").nullable();
        })
        .await
}
