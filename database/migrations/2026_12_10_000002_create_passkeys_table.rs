use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("passkeys", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name").length(100);
            // Hex: the authenticator's credential ID, the account handle it was given, the public
            // key and its settings, and the signature counter and backup flags.
            table.string("credential_id").length(2048).unique();
            table.string("user_handle").length(128).index();
            table.text("static_state");
            table.string("dynamic_state").length(32);
            table.timestamp("last_used_at").nullable();
            table.timestamps();
        })
        .await
}
