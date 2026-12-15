use laravel::db::Transaction;

/// Accounts that act on their own, such as the API's integrations: they have a role and show in
/// the audit log by name, but never sign in.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.boolean("service_account").default(false);
        })
        .await
}
