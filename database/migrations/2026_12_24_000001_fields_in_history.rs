use laravel::db::AnyTransaction;

/// Fields are kept with the rest of an item's content: revisions and proposed changes snapshot the
/// type's own fields (`fields`) and the module page fields (`module_fields`), and a translation keeps
/// its translated text fields. `NULL` in a revision means it's from before fields were kept.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for table in ["page_revisions", "page_changes"] {
        tx.schema()
            .alter(table, |table| {
                table.text("fields").nullable();
                table.text("module_fields").nullable();
            })
            .await?;
    }
    tx.schema()
        .alter("page_translations", |table| {
            table.text("fields").nullable();
        })
        .await
}
