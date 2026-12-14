use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Apps staff register for one site, with the scopes they may ask for there. Apps that
    // registered themselves keep `NULL`s.
    tx.schema()
        .alter("oauth_clients", |table| {
            table.big_integer("site_id").nullable();
            table.foreign_id("registered_by").nullable().references("users").null_on_delete();
            table.text("scopes").nullable();
            table.index(["site_id"]);
        })
        .await?;
    // A connection to the API can hold more scopes than 100 characters' worth.
    tx.schema()
        .alter("oauth_connections", |table| {
            table.text("scopes").change();
        })
        .await
}
