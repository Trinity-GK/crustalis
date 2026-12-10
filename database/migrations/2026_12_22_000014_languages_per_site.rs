use laravel::db::AnyTransaction;

/// Each site may offer some of the app's languages and write its pages in its own default one
/// (docs/multi-site.md). Empty: the app's languages, as before.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("sites", |table| {
            table.string("locales").length(255).nullable();
            table.string("default_locale").length(16).nullable();
        })
        .await
}
