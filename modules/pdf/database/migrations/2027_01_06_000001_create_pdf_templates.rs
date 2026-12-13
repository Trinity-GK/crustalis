use laravel::db::AnyTransaction;

/// PDF templates staff changed, and every save of them (docs/features/pdf.md). A template no one
/// changed has no row: the module's own markup is used.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("pdf_templates", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("key").length(64);
            table.timestamps();
            table.unique(["site_id", "key"]);
        })
        .await?;

    tx.schema()
        .create("pdf_template_versions", |table| {
            table.id();
            table.foreign_id("template_id").references("pdf_templates").cascade_on_delete();
            table.text("source");
            table.string("note").length(255).default("");
            table.big_integer("created_by").nullable();
            table.timestamps();
        })
        .await?;

    Ok(())
}
