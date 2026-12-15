use laravel::db::Transaction;

/// Integration tokens: a service account's, made by staff, optionally only for some addresses.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("personal_access_tokens", |table| {
            table.string("kind").length(16).default("personal");
            table.text("allowed_ips").nullable();
        })
        .await
}
