use laravel::db::AnyTransaction;

/// Reports belong to the site whose page was blocked (docs/multi-site.md); existing ones to the
/// default site.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("csp_reports", |table| {
            table.big_integer("site_id").default(1);
            table.drop_unique(["directive", "blocked", "document_path"]);
            table.unique(["site_id", "directive", "blocked", "document_path"]);
        })
        .await
}
