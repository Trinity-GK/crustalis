use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("role").length(20).default("user").index();
            table.timestamp("suspended_at").nullable();
        })
        .await
}
