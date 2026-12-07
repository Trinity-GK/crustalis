use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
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
        .await?;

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
        .await?;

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
