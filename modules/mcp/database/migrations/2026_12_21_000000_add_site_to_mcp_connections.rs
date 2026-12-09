use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // A connection works only on the site it was made on, as the token's audience (RFC 8707).
    tx.schema()
        .alter("mcp_connections", |table| {
            table.big_integer("site_id").default(1);
            table.index(["site_id"]);
        })
        .await
}
