use laravel::db::AnyTransaction;

/// Integration tokens: a service account's, made by staff, optionally only for some addresses.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("personal_access_tokens", |table| {
            table.string("kind").length(16).default("personal");
            table.text("allowed_ips").nullable();
        })
        .await
}
