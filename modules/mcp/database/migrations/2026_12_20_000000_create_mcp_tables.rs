use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // AI apps that registered themselves (OAuth dynamic client registration). Public clients: no
    // secret, so PKCE and the exact redirect address are what tie a sign-in to the app.
    tx.schema()
        .create("mcp_clients", |table| {
            table.id();
            table.string("client_id").length(64).unique();
            table.string("name").length(100);
            table.text("redirect_uris");
            table.timestamp("last_used_at").nullable();
            table.timestamps();
        })
        .await?;

    // One per person and app (or personal token): what Settings → AI assistants lists and revokes.
    tx.schema()
        .create("mcp_connections", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("mcp_client_id").nullable().constrained().cascade_on_delete();
            table.string("name").length(100);
            table.string("scopes").length(100);
            table.timestamp("last_used_at").nullable();
            table.timestamp("expires_at").nullable();
            table.timestamps();
        })
        .await?;

    // Only hashes are stored. `kind` is access, refresh or personal.
    tx.schema()
        .create("mcp_tokens", |table| {
            table.id();
            table.foreign_id("mcp_connection_id").constrained().cascade_on_delete();
            table.string("kind").length(16);
            table.string("token_hash").length(64).unique();
            table.timestamp("expires_at").nullable();
            table.timestamp("used_at").nullable();
            table.timestamps();
        })
        .await
}
