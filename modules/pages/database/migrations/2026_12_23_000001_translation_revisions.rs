use laravel::db::AnyTransaction;

/// Translations keep revisions too: a revision with a locale is a snapshot of that translation;
/// empty is the original page, as every revision so far.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("page_revisions", |table| {
            table.string("locale").length(8).default("");
        })
        .await
}
