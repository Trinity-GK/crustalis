use laravel::db::AnyTransaction;

/// Content types defined in the admin (Admin → Content model), per site. Their items are `pages`
/// rows like every other type's; this is only the definition (see `support::content_model`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("content_models", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            // `pages.content_type` for its items, and its permissions' `content.{key}.…`.
            table.string("key").length(40);
            table.string("singular").length(60);
            table.string("plural").length(60);
            // The first segment of its items' site addresses.
            table.string("prefix").length(40);
            table.string("icon").length(60);
            // Its fields, as `support::content_model::FieldDef` JSON.
            table.text("fields");
            table.timestamps();
            table.unique(["site_id", "key"]);
            table.unique(["site_id", "prefix"]);
        })
        .await
}
