use laravel::db::AnyTransaction;

/// What made an entry when that's more exact than its actor, such as `api_token:12` or
/// `api_app:3`: the API lists its recent writes by token or app from it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("audit_logs", |table| {
            table.string("source").length(64).nullable().index();
        })
        .await
}
