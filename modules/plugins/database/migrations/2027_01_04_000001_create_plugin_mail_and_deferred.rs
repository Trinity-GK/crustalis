use laravel::db::AnyTransaction;

/// What plugins email (`plugin_mails`, which the limits are counted from, refusals included) and
/// the calls they asked to have later (`plugin_deferred`). Each site's limits for a plugin live with
/// its switch, empty for the defaults.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plugin_mails", |table| {
            table.id();
            table.big_integer("plugin_id");
            table.big_integer("site_id");
            table.string("template").length(120);
            // A hash of the address, or `audience:<key>`.
            table.string("recipient").length(200);
            table.integer("count").default(1);
            table.string("once_key").length(200).nullable();
            table.string("status").length(20);
            table.string("error").length(500).nullable();
            table.timestamps();
            table.index(["plugin_id", "site_id", "created_at"]);
            table.index(["plugin_id", "site_id", "recipient"]);
        })
        .await?;
    tx.schema()
        .create("plugin_deferred", |table| {
            table.id();
            table.big_integer("plugin_id");
            table.big_integer("site_id");
            table.string("name").length(60);
            table.text("data");
            table.timestamp("due_at").index();
            table.timestamps();
            table.index(["plugin_id", "site_id"]);
        })
        .await?;
    tx.schema()
        .alter("plugin_sites", |table| {
            table.integer("mail_per_hour").nullable();
            table.integer("mail_per_day").nullable();
        })
        .await
}
