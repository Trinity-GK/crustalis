use laravel::db::AnyTransaction;

/// Addresses not to email (by hash), the provider's id for each send so bounces find it, and the
/// installation's bounce settings: the webhook secret and the SMTP bounce mailbox.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("email_suppressions", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            table.string("address_hash").length(64);
            table.string("scope").length(80);
            table.string("reason").length(20);
            table.string("source").length(64).default("");
            table.timestamps();
            table.unique(["site_id", "address_hash", "scope"]);
        })
        .await?;

    tx.schema()
        .alter("email_sends", |table| {
            table.string("provider_message_id").nullable().index();
            table.index(["site_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("email_bounce_settings", |table| {
            table.id();
            table.text("webhook_secret").nullable();
            table.string("mailbox_host").default("");
            table.integer("mailbox_port").default(993);
            table.string("mailbox_username").default("");
            table.text("mailbox_password").nullable();
            table.timestamp("mailbox_checked_at").nullable();
            table.string("mailbox_error").nullable();
            table.timestamps();
        })
        .await
}
