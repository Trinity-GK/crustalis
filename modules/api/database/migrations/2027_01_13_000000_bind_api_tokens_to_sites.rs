use laravel::db::AnyTransaction;

/// A token works only on the site it was made on. Tokens made before 2.1 keep `NULL` and work on
/// every site, as they did, until they're revoked.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("personal_access_tokens", |table| {
            table.big_integer("site_id").nullable();
            table.index(["user_id", "site_id"]);
        })
        .await
}
