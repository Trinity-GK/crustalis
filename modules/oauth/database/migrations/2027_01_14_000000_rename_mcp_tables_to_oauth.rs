use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // The OAuth server moved from the mcp module to its own, for the API's apps as well as AI
    // assistants: its tables keep their rows under the new names.
    tx.schema().rename("mcp_clients", "oauth_clients").await?;
    tx.schema().rename("mcp_connections", "oauth_connections").await?;
    tx.schema().rename("mcp_tokens", "oauth_tokens").await?;
    tx.schema()
        .alter("oauth_connections", |table| {
            table.rename_column("mcp_client_id", "oauth_client_id");
        })
        .await?;
    tx.schema()
        .alter("oauth_tokens", |table| {
            table.rename_column("mcp_connection_id", "oauth_connection_id");
        })
        .await
}
