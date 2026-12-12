use laravel::db::AnyTransaction;

/// The person tokens plugins get in place of who an event is about: tied to one plugin and site,
/// for 30 days. The address is kept encrypted, with its hash to find it when the person asks for
/// their data to be deleted.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plugin_people", |table| {
            table.id();
            table.string("token").length(40).unique();
            table.big_integer("plugin_id").index();
            table.big_integer("site_id");
            table.big_integer("user_id").nullable().index();
            table.text("address").nullable();
            table.string("address_hash").length(64).default("").index();
            table.timestamp("expires_at").index();
            table.timestamps();
        })
        .await
}
