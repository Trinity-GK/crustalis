use laravel::db::AnyTransaction;

/// The media library's files. Until 2.0 the kernel's `create_content_and_token_tables` made this
/// table, so a site that ran that one already has it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("media").await? {
        return Ok(());
    }

    tx.schema()
        .create("media", |table| {
            table.id();
            table.foreign_id("uploaded_by").nullable().references("users").null_on_delete();
            table.string("disk").length(32);
            table.string("directory").length(64).unique();
            table.string("original_name");
            table.string("mime").length(64);
            table.big_integer("size");
            table.integer("width");
            table.integer("height");
            table.string("alt").length(255).nullable();
            table.timestamps();
        })
        .await
}
