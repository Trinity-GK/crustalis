use laravel::db::AnyTransaction;

/// Globals defined in Admin → Content model: one set of field values per site, such as the company
/// details or the footer text, with no page of their own (see `support::globals`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("content_globals", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            // How templates reach it: `globals.{key}` in the site's shared props.
            table.string("key").length(40);
            table.string("name").length(60);
            // Its fields, as `support::content_model::FieldDef` JSON.
            table.text("fields");
            // Checked values as JSON, `{field: value}`.
            table.text("values").nullable();
            // Each language's own text fields, `{locale: {field: value}}`.
            table.text("translations").nullable();
            table.timestamps();
            table.unique(["site_id", "key"]);
        })
        .await
}
