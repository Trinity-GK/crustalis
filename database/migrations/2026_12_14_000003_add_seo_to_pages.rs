use laravel::db::AnyTransaction;

/// Per-page search and sharing overrides. Every one is optional: an empty value falls back to the
/// page's title, its excerpt, or the generated `/og/` card (see `docs/content.md`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("pages", |table| {
            table.string("seo_title").nullable();
            table.string("seo_description").length(300).nullable();
            table.big_integer("seo_image_id").nullable();
            table.boolean("noindex").default(false);
        })
        .await?;

    Ok(())
}
